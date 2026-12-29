# Module 07 Drills — Lifetimes & the Borrow Checker

Katas to build muscle memory. Rules:

1. **Blank file, no peeking.** Use a scratch crate (`cargo new --lib /tmp/kata07`) or a single file
   compiled with `rustc --edition 2024 --crate-type lib kata.rs` (add `--test` to run tests).
2. **Start a timer.** Stop when it compiles *and* your quick tests pass. Record the time.
3. **Check yourself** against the "What to check" list, then compare with the reference solution.
4. **Repeat on schedule:** first on the day it is introduced (day 0), then on **day 1, 3, 7, 14
   and 30**. Once you beat the target time twice in a row, move to the 14/30-day reviews only.
5. Type every signature by hand. The point is to make `<'a>`, `&'a str`, `impl<'a>`, `'_` and
   `for<'a>` feel automatic, so you stop deliberating over them.

| # | Kata | Target | Introduced (day of module) |
|---|---|---|---|
| D1 | `longest` / `shortest` / `longest_of` / `pick_first` | 5 min | 1 |
| D2 | Elision expansion flash-cards | 5 min | 1 |
| D3 | `Excerpt<'a>` view struct | 8 min | 2 |
| D4 | Zero-copy `Tokenizer<'a>` iterator | 15 min | 2 |
| D5 | `StrSplit<'h, 'd>` | 12 min | 3 |
| D6 | `'static`: spawn vs scope + `TypeMap` | 10 min | 3 |
| D7 | Variance: `overwrite` + covariance helpers | 8 min | 4 |
| D8 | HRTB: `call_on_local` + `Pipeline` | 10 min | 4 |
| D9 | Borrowing iterators: `impl Iterator`, `use<..>`, custom `Iter` + `IntoIterator for &T` | 12 min | 5 |
| D10 | Split borrows: fields, `split_at_mut`, `get_disjoint_mut` | 8 min | 6 |
| D11 | Arena graph with `NodeId` + BFS | 15 min | 6 |
| D12 | Cache via entry API + problem case #3 workarounds | 12 min | 7 |

---

## D1 — longest and friends (5 min)

Write from memory:

- `longest(a, b)` and `shortest(a, b)` (ties return `a`);
- `longest_of(items: &[&str]) -> Option<&str>`, where the result must outlive the slice (first wins
  on ties);
- `pick_first(a, b) -> &str`, where the caller may drop `b` early.

**What to check:** `longest_of` ties its output to the *inner* `'a`, not to the slice borrow;
`pick_first` gives `b` its own elided lifetime; you used `reduce` (not `max_by_key`, which returns
the *last* maximum).

<details><summary>Reference solution</summary>

```rust
pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.len() > a.len() { b } else { a }
}

pub fn shortest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if b.len() < a.len() { b } else { a }
}

pub fn longest_of<'a>(items: &[&'a str]) -> Option<&'a str> {
    items
        .iter()
        .copied()
        .reduce(|best, s| if s.len() > best.len() { s } else { best })
}

pub fn pick_first<'a>(a: &'a str, _b: &str) -> &'a str {
    a
}

#[test]
fn d1() {
    let text = String::from("aa bbb cc");
    let best;
    {
        let words: Vec<&str> = text.split(' ').collect();
        best = longest_of(&words);
    }
    assert_eq!(best, Some("bbb"));
    assert_eq!(longest("ab", "cd"), "ab");
    assert_eq!(shortest("abc", "d"), "d");
}
```
</details>

---

## D2 — elision flash-cards (5 min)

On paper or in a comment, write the fully expanded signature (or "E0106") for each:

```text
1. fn a(x: &str) -> &str
2. fn b(x: &str, y: &str) -> bool
3. fn c(x: &str, y: &str) -> &str
4. fn d(&self, y: &str) -> &str
5. fn e(x: &mut Vec<i32>) -> &mut i32
6. fn f(x: &str, n: usize) -> (&str, &str)
7. fn g<'a>(x: &'a str, y: &str) -> &str
8. fn h(s: &str) -> impl Iterator<Item = &str>
9. fn i(&mut self) -> Iter<'_, u8>
10. fn j() -> &str
```

**What to check:** count the input lifetimes first; remember `&mut` inputs count; rule 3 uses
`&self`'s lifetime.

<details><summary>Reference solution</summary>

```text
1. fn a<'x>(x: &'x str) -> &'x str                                  (rule 2)
2. fn b<'x, 'y>(x: &'x str, y: &'y str) -> bool                     (no output lifetime: fine)
3. E0106                                                            (two inputs, no self)
4. fn d<'s, 'y>(&'s self, y: &'y str) -> &'s str                    (rule 3)
5. fn e<'x>(x: &'x mut Vec<i32>) -> &'x mut i32                     (rule 2)
6. fn f<'x>(x: &'x str, n: usize) -> (&'x str, &'x str)             (rule 2, both outputs)
7. E0106                                                            ('a + one fresh = two inputs)
8. fn h<'x>(s: &'x str) -> impl Iterator<Item = &'x str>            (rule 2; RPIT also captures 'x)
9. fn i<'s>(&'s mut self) -> Iter<'s, u8>                           (rule 2/3)
10. E0106                                                           (no inputs; maybe you meant 'static)
```
</details>

---

## D3 — `Excerpt<'a>` view (8 min)

A `Copy` struct holding `text: &'a str` with `new`, `text()`, `sentences() -> Vec<&'a str>`
(split on `.`, `!`, `?`, trimmed, non-empty) and `first_containing(&self, word: &str) ->
Option<&'a str>`. Write a test proving the results outlive the `Excerpt` *and* the `word`.

**What to check:** every returned slice is `&'a str`, not elided; `word` is unrelated to the
output; you used `impl<'a> Excerpt<'a>`.

<details><summary>Reference solution</summary>

```rust
#[derive(Debug, Clone, Copy)]
pub struct Excerpt<'a> {
    text: &'a str,
}

impl<'a> Excerpt<'a> {
    pub fn new(text: &'a str) -> Self {
        Excerpt { text }
    }

    pub fn text(&self) -> &'a str {
        self.text
    }

    pub fn sentences(&self) -> Vec<&'a str> {
        self.text
            .split(['.', '!', '?'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    }

    pub fn first_containing(&self, word: &str) -> Option<&'a str> {
        self.sentences().into_iter().find(|s| s.contains(word))
    }
}

#[test]
fn d3() {
    let owned = String::from("One fish. Two fish! Red?");
    let found;
    {
        let e = Excerpt::new(&owned);
        let w = String::from("Two");
        found = e.first_containing(&w);
    }
    assert_eq!(found, Some("Two fish"));
}
```
</details>

---

## D4 — zero-copy `Tokenizer<'a>` (15 min)

`Tokenizer<'a> { src: &'a str, pos: usize }` implementing `Iterator<Item = &'a str>`: skip ASCII
whitespace, then yield an identifier `[A-Za-z_][A-Za-z0-9_]*`, a number `[0-9]+`, or a single char
(which must be UTF-8 safe). Add `remaining(&self) -> &'a str` and `FusedIterator`.

**What to check:** `type Item = &'a str`; no `String` anywhere; multi-byte chars are not split
(`len_utf8`); tokens survive after the tokenizer is dropped.

<details><summary>Reference solution</summary>

```rust
use std::iter::FusedIterator;

pub struct Tokenizer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Tokenizer<'a> {
    pub fn new(src: &'a str) -> Self {
        Tokenizer { src, pos: 0 }
    }

    pub fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }
}

impl<'a> Iterator for Tokenizer<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let rest = self.remaining();
        let trimmed = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        self.pos += rest.len() - trimmed.len();
        let bytes = trimmed.as_bytes();
        let len = match *bytes.first()? {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => bytes
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                .count(),
            b'0'..=b'9' => bytes.iter().take_while(|b| b.is_ascii_digit()).count(),
            _ => trimmed.chars().next()?.len_utf8(),
        };
        self.pos += len;
        Some(&trimmed[..len])
    }
}

impl FusedIterator for Tokenizer<'_> {}

#[test]
fn d4() {
    let src = String::from("let π = x1+42;");
    let toks: Vec<&str>;
    {
        toks = Tokenizer::new(&src).collect();
    }
    assert_eq!(toks, ["let", "π", "=", "x1", "+", "42", ";"]);
}
```
</details>

---

## D5 — `StrSplit<'h, 'd>` (12 min)

Re-implement `str::split` for a `&str` delimiter with **two** lifetimes, plus
`until_char(s: &str, c: char) -> &str` that builds the delimiter locally. Match std semantics:
`"a,b,"` gives `["a", "b", ""]`, and `""` gives `[""]`.

**What to check:** `remainder: Option<&'h str>`; `as_mut()?`; `take()` on the last piece;
`impl<'h> Iterator for StrSplit<'h, '_>`; `until_char` compiles (it would not with one lifetime).

<details><summary>Reference solution</summary>

```rust
pub struct StrSplit<'h, 'd> {
    remainder: Option<&'h str>,
    delimiter: &'d str,
}

impl<'h, 'd> StrSplit<'h, 'd> {
    pub fn new(haystack: &'h str, delimiter: &'d str) -> Self {
        StrSplit { remainder: Some(haystack), delimiter }
    }
}

impl<'h> Iterator for StrSplit<'h, '_> {
    type Item = &'h str;

    fn next(&mut self) -> Option<&'h str> {
        let rest = self.remainder.as_mut()?;
        if let Some(i) = rest.find(self.delimiter) {
            let item = &rest[..i];
            *rest = &rest[i + self.delimiter.len()..];
            Some(item)
        } else {
            self.remainder.take()
        }
    }
}

pub fn until_char(s: &str, c: char) -> &str {
    let mut buf = [0u8; 4];
    let delim = c.encode_utf8(&mut buf);
    StrSplit::new(s, delim).next().expect("at least one item")
}

#[test]
fn d5() {
    assert_eq!(StrSplit::new("a,b,", ",").collect::<Vec<_>>(), ["a", "b", ""]);
    assert_eq!(StrSplit::new("", ",").collect::<Vec<_>>(), [""]);
    assert_eq!(until_char("key=value", '='), "key");
}
```
</details>

---

## D6 — `'static`: spawn vs scope, and a `TypeMap` (10 min)

1. `spawn_sum(v: Vec<u64>) -> u64` using `thread::spawn`.
2. `scoped_max(v: &[u64]) -> Option<u64>` using `thread::scope` on two halves.
3. `TypeMap` with `insert<T: 'static>(&mut self, v: T)` and `get<T: 'static>(&self) -> Option<&T>`.

**What to check:** `move` in (1) and why it makes the closure `'static`; no `'static` needed in
(2); you can explain why `Any` requires `'static`.

<details><summary>Reference solution</summary>

```rust
use std::any::{Any, TypeId};
use std::collections::HashMap;

pub fn spawn_sum(v: Vec<u64>) -> u64 {
    std::thread::spawn(move || v.iter().sum()).join().unwrap()
}

pub fn scoped_max(v: &[u64]) -> Option<u64> {
    let (l, r) = v.split_at(v.len() / 2);
    std::thread::scope(|s| {
        let hl = s.spawn(|| l.iter().copied().max());
        let hr = s.spawn(|| r.iter().copied().max());
        hl.join().unwrap().max(hr.join().unwrap())
    })
}

#[derive(Default)]
pub struct TypeMap(HashMap<TypeId, Box<dyn Any>>);

impl TypeMap {
    pub fn insert<T: 'static>(&mut self, v: T) {
        self.0.insert(TypeId::of::<T>(), Box::new(v));
    }

    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.0.get(&TypeId::of::<T>())?.downcast_ref()
    }
}

#[test]
fn d6() {
    assert_eq!(spawn_sum(vec![1, 2, 3]), 6);
    assert_eq!(scoped_max(&[3, 9, 2, 7]), Some(9));
    assert_eq!(scoped_max(&[]), None);
    let mut m = TypeMap::default();
    m.insert(5u8);
    m.insert(String::from("s"));
    assert_eq!(m.get::<u8>(), Some(&5));
    assert_eq!(m.get::<i32>(), None);
}
```
</details>

---

## D7 — variance (8 min)

1. Write `overwrite<'a>(target: &mut &'a str, src: &'a str)` and, in a comment, the 6-line
   `main` that would be a use-after-free if `&mut T` were covariant. Compile it and confirm E0597.
2. Write `shorten_vec<'a>(v: Vec<&'static str>, _anchor: &'a str) -> Vec<&'a str>` (body: `v`).
3. Write `as_static_consumer(f: fn(&str) -> usize) -> fn(&'static str) -> usize` (body: `f`) and
   name the variance that makes it legal.

**What to check:** you can state "anything you can write through is invariant"; (3) is
contravariance (argument position).

<details><summary>Reference solution</summary>

```rust
pub fn overwrite<'a>(target: &mut &'a str, src: &'a str) {
    *target = src;
}

// Rejected with E0597 ("type annotation requires that `local` is borrowed for `'static`"):
// let mut t: &'static str = "static";
// {
//     let local = String::from("short");
//     overwrite(&mut t, &local);   // would store a dangling pointer into a 'static slot
// }
// println!("{t}");

pub fn shorten_vec<'a>(v: Vec<&'static str>, _anchor: &'a str) -> Vec<&'a str> {
    v // Vec<T> is covariant in T, and &'static str <: &'a str
}

pub fn as_static_consumer(f: fn(&str) -> usize) -> fn(&'static str) -> usize {
    f // fn(T) is contravariant in T: accepting ANY &str is more general than accepting &'static str
}

#[test]
fn d7() {
    let local = String::from("x");
    let mut v = shorten_vec(vec!["a"], &local);
    v.push(&local);
    assert_eq!(v, ["a", "x"]);
    assert_eq!(as_static_consumer(str::len)("abc"), 3);
}
```
</details>

---

## D8 — higher-ranked bounds (10 min)

1. `call_on_local<F>(f: F) -> String` that calls `f` on a `String` created inside the function.
2. `Pipeline` storing `Vec<Box<dyn Fn(&str) -> &str>>` with a builder `stage(self, f) -> Self` and
   `run<'s>(&self, input: &'s str) -> &'s str`.
3. In a comment, write the explicit `for<'a>` form of the `Box<dyn ...>` type.

**What to check:** the bound is `for<'a> Fn(&'a str) -> &'a str` (or the elided equivalent);
`stage` needs `F: ... + 'static` because of the default object lifetime; `run`'s output is tied to
`input`, not to `&self`.

<details><summary>Reference solution</summary>

```rust
pub fn call_on_local<F>(f: F) -> String
where
    F: for<'a> Fn(&'a str) -> &'a str,
{
    let local = String::from("  [hello]  ");
    f(&local).to_owned()
}

// Box<dyn for<'a> Fn(&'a str) -> &'a str + 'static>
type Stage = Box<dyn Fn(&str) -> &str>;

#[derive(Default)]
pub struct Pipeline {
    stages: Vec<Stage>,
}

impl Pipeline {
    pub fn stage<F>(mut self, f: F) -> Self
    where
        F: Fn(&str) -> &str + 'static,
    {
        self.stages.push(Box::new(f));
        self
    }

    pub fn run<'s>(&self, input: &'s str) -> &'s str {
        self.stages.iter().fold(input, |acc, f| f(acc))
    }
}

#[test]
fn d8() {
    assert_eq!(call_on_local(str::trim), "[hello]");
    let p = Pipeline::default()
        .stage(str::trim)
        .stage(|s| s.trim_matches(|c| c == '[' || c == ']'));
    let input = String::from(" [x] ");
    let out;
    {
        let p = p;
        out = p.run(&input);
    }
    assert_eq!(out, "x");
}
```
</details>

---

## D9 — returning borrowing iterators (12 min)

1. `evens(v: &[i32]) -> impl Iterator<Item = &i32>`.
2. `index_range<T>(v: &[T]) -> impl Iterator<Item = usize> + use<T>`, plus a test that drops `v`
   before consuming the iterator.
3. `Stack<T> { items: Vec<T> }` with `iter(&self) -> Iter<'_, T>` (your own struct yielding items
   top-first) and `impl<'a, T> IntoIterator for &'a Stack<T>`.

**What to check:** the `use<T>` capture; `Iter<'a, T>` copies its `&'a [T]` out of `self` (or uses
`split_last`) so items are `&'a T`; `for x in &stack` works.

<details><summary>Reference solution</summary>

```rust
pub fn evens(v: &[i32]) -> impl Iterator<Item = &i32> {
    v.iter().filter(|x| **x % 2 == 0)
}

pub fn index_range<T>(v: &[T]) -> impl Iterator<Item = usize> + use<T> {
    0..v.len()
}

pub struct Stack<T> {
    items: Vec<T>,
}

pub struct Iter<'a, T> {
    rest: &'a [T],
}

impl<T> Stack<T> {
    pub fn iter(&self) -> Iter<'_, T> {
        Iter { rest: &self.items }
    }
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        // `self.rest` is a `&'a [T]` (Copy): split_last on the copy yields `&'a` pieces.
        let (last, rest) = self.rest.split_last()?;
        self.rest = rest;
        Some(last)
    }
}

impl<'a, T> IntoIterator for &'a Stack<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[test]
fn d9() {
    let it;
    {
        let v = vec![1, 2, 3];
        it = index_range(&v);
    }
    assert_eq!(it.count(), 3);
    assert_eq!(evens(&[1, 2, 4]).count(), 2);
    let s = Stack { items: vec![1, 2, 3] };
    let mut out = Vec::new();
    for x in &s {
        out.push(*x);
    }
    assert_eq!(out, [3, 2, 1]);
}
```
</details>

---

## D10 — split borrows (8 min)

1. `struct Game { players: Vec<String>, log: Vec<String> }` with `greet_all(&mut self)` that pushes
   `"hi {p}"` into `log` while iterating `players`, **without** cloning.
2. `transfer(v: &mut [i64], from, to, amt) -> bool` with `get_disjoint_mut`.
3. `swap_ends(v: &mut [u8])`: swap the first and last elements using `split_first_mut` and
   `split_last_mut` (no `slice::swap`).

**What to check:** (1) uses fields directly, not getters; (2) returns `false` on equal or
out-of-range indices; (3) handles length 0 and 1.

<details><summary>Reference solution</summary>

```rust
pub struct Game {
    pub players: Vec<String>,
    pub log: Vec<String>,
}

impl Game {
    pub fn greet_all(&mut self) {
        for p in &self.players {
            self.log.push(format!("hi {p}"));
        }
    }
}

pub fn transfer(v: &mut [i64], from: usize, to: usize, amt: i64) -> bool {
    match v.get_disjoint_mut([from, to]) {
        Ok([a, b]) => {
            *a -= amt;
            *b += amt;
            true
        }
        Err(_) => false,
    }
}

pub fn swap_ends(v: &mut [u8]) {
    if let Some((first, rest)) = v.split_first_mut()
        && let Some((last, _)) = rest.split_last_mut()
    {
        std::mem::swap(first, last);
    }
}

#[test]
fn d10() {
    let mut g = Game { players: vec!["a".into()], log: vec![] };
    g.greet_all();
    assert_eq!(g.log, ["hi a"]);
    let mut b = [5, 0];
    assert!(transfer(&mut b, 0, 1, 2));
    assert!(!transfer(&mut b, 1, 1, 2));
    assert_eq!(b, [3, 2]);
    let mut s = [1, 2, 3];
    swap_ends(&mut s);
    assert_eq!(s, [3, 2, 1]);
    let mut one = [9];
    swap_ends(&mut one);
    assert_eq!(one, [9]);
}
```
</details>

---

## D11 — arena graph (15 min)

`Graph<T>` with `nodes: Vec<Node<T>>`, `Node { data: T, edges: Vec<NodeId> }`,
`NodeId(usize)` (`Copy`); `add_node`, `add_edge`, `neighbors(&self, id) -> impl Iterator<Item =
NodeId> + '_`, and `bfs(&self, start) -> Vec<NodeId>`. Make a cycle in the test.

**What to check:** no lifetimes on `Graph`; `visited: Vec<bool>`; neighbours in insertion order;
the cycle terminates.

<details><summary>Reference solution</summary>

```rust
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeId(pub usize);

struct Node<T> {
    data: T,
    edges: Vec<NodeId>,
}

pub struct Graph<T> {
    nodes: Vec<Node<T>>,
}

impl<T> Graph<T> {
    pub fn new() -> Self {
        Graph { nodes: Vec::new() }
    }

    pub fn add_node(&mut self, data: T) -> NodeId {
        self.nodes.push(Node { data, edges: Vec::new() });
        NodeId(self.nodes.len() - 1)
    }

    pub fn add_edge(&mut self, from: NodeId, to: NodeId) {
        assert!(to.0 < self.nodes.len());
        self.nodes[from.0].edges.push(to);
    }

    pub fn data(&self, id: NodeId) -> &T {
        &self.nodes[id.0].data
    }

    pub fn neighbors(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes[id.0].edges.iter().copied()
    }

    pub fn bfs(&self, start: NodeId) -> Vec<NodeId> {
        let mut seen = vec![false; self.nodes.len()];
        let mut q = VecDeque::from([start]);
        let mut out = Vec::new();
        seen[start.0] = true;
        while let Some(id) = q.pop_front() {
            out.push(id);
            for n in self.neighbors(id) {
                if !seen[n.0] {
                    seen[n.0] = true;
                    q.push_back(n);
                }
            }
        }
        out
    }
}

#[test]
fn d11() {
    let mut g = Graph::new();
    let a = g.add_node("a");
    let b = g.add_node("b");
    let c = g.add_node("c");
    g.add_edge(a, b);
    g.add_edge(b, c);
    g.add_edge(c, a);
    assert_eq!(g.bfs(b), [b, c, a]);
    assert_eq!(*g.data(c), "c");
}
```
</details>

---

## D12 — entry API and problem case #3 (12 min)

1. `Cache<K, V>` with `hits`/`misses` counters and `get_or_insert_with(&mut self, k, f) -> &V`
   using `match self.map.entry(k)`.
2. `get_default(map: &mut HashMap<u32, String>, k) -> &mut String` written **twice**: with
   `entry`, and with the check-then-borrow pattern (no `entry`).
3. `last_mut(head: &mut Node) -> &mut Node` for a `Box`-linked list.
4. First write the *naive* versions of (2) and (3), read the errors, and say "problem case #3"
   out loud. Then fix them.

**What to check:** the counters are updated inside the match arms (split borrow of fields);
`into_mut()`/`insert()` return the map-lifetime reference; the cursor loop uses `is_some()`.

<details><summary>Reference solution</summary>

```rust
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::Hash;

pub struct Cache<K, V> {
    map: HashMap<K, V>,
    pub hits: u64,
    pub misses: u64,
}

impl<K: Hash + Eq, V> Cache<K, V> {
    pub fn new() -> Self {
        Cache { map: HashMap::new(), hits: 0, misses: 0 }
    }

    pub fn get_or_insert_with(&mut self, k: K, f: impl FnOnce() -> V) -> &V {
        match self.map.entry(k) {
            Entry::Occupied(e) => {
                self.hits += 1;
                e.into_mut()
            }
            Entry::Vacant(e) => {
                self.misses += 1;
                e.insert(f())
            }
        }
    }
}

pub fn get_default(map: &mut HashMap<u32, String>, k: u32) -> &mut String {
    map.entry(k).or_default()
}

#[allow(clippy::map_entry)] // deliberately showing the general pattern
pub fn get_default_no_entry(map: &mut HashMap<u32, String>, k: u32) -> &mut String {
    if !map.contains_key(&k) {
        map.insert(k, String::new());
    }
    map.get_mut(&k).unwrap()
}

pub struct Node {
    pub val: i32,
    pub next: Option<Box<Node>>,
}

pub fn last_mut(head: &mut Node) -> &mut Node {
    let mut cur = head;
    while cur.next.is_some() {
        cur = cur.next.as_mut().unwrap();
    }
    cur
}

#[test]
fn d12() {
    let mut c = Cache::new();
    assert_eq!(*c.get_or_insert_with("a", || 1), 1);
    assert_eq!(*c.get_or_insert_with("a", || 2), 1);
    assert_eq!((c.hits, c.misses), (1, 1));
    let mut m = HashMap::new();
    get_default(&mut m, 1).push('x');
    get_default_no_entry(&mut m, 1).push('y');
    assert_eq!(m[&1], "xy");
    let mut l = Node { val: 1, next: Some(Box::new(Node { val: 2, next: None })) };
    last_mut(&mut l).val = 5;
    assert_eq!(l.next.unwrap().val, 5);
}
```
</details>

---

## Spaced review of earlier modules

On the days marked "review" in the README plan, redo (blank file, timed) two katas each from:

- `modules/02-ownership-borrowing/drills.md` (day 3): ownership and slices underpin everything here;
- `modules/05-collections-iterators-closures/drills.md` (day 5): iterator adapters and closures;
- `modules/06-traits-generics/drills.md` (day 8): generics and `dyn`, needed for bounds and HRTB.
