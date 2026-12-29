# Module 08 Drills — Smart Pointers, Interior Mutability & Data Structures

Katas for muscle memory. Rules:

1. **Blank file, no peeking.** Use a scratch crate (`cargo new --lib /tmp/kata08`) or a single
   file. Compile and test it with `rustc --edition 2024 --test kata.rs && ./kata`.
2. **Start a timer.** Stop when it compiles *and* your quick tests pass. Record the time.
3. **Check yourself** against the "What to check" list, then compare with the reference solution.
4. **Repeat on schedule:** on the day it's introduced (day 0), then **day 1, 3, 7, 14 and 30**.
   Once you beat the target time twice in a row, drop to the 14- and 30-day reviews only.
5. Write the tests too (two or three asserts are enough). For list and tree katas, always include
   the "a million elements don't overflow on drop" test. It's the one that catches real bugs.

| # | Kata | Target | Introduced (day of module) |
|---|---|---|---|
| D1 | `Box` expression tree: `eval` + `Display` | 8 min | 1 |
| D2 | `Rc`/`Weak` count flash-cards | 5 min | 2 |
| D3 | Shared clicker: `Rc<Cell<u64>>` | 5 min | 2 |
| D4 | Memoized `fib` behind `&self` with `RefCell` | 8 min | 3 |
| D5 | `Cow` escape + `to_mut` clamp | 8 min | 4 |
| D6 | `OnceLock` config + `LazyLock` table + `OnceCell` field | 6 min | 4 |
| D7 | `Defer` scope guard + drop-order prediction | 8 min | 5 |
| D8 | `Stack<T>`: push/pop/peek/peek_mut + iterative `Drop` | 10 min | 6 |
| D9 | `Stack<T>` iterators: `IntoIter`, `Iter`, `IterMut` | 12 min | 6 |
| D10 | BST: cursor `insert`/`contains` + in-order `Iter` | 15 min | 8 |
| D11 | Tree with `Weak` parents: `add_child`, `path_to_root` | 10 min | 9 |
| D12 | Arena graph: `add_node`, `add_edge`, BFS, topo sort | 15 min | 10 |
| D13 | `MyRefCell` on `UnsafeCell` with guards | 15 min | 11 |
| D14 | Observer bus with `Weak<dyn Observer>` | 10 min | 7 |

---

## D1 — `Box` expression tree (8 min)

Write `enum Expr { Num(i64), Add(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>), Neg(Box<Expr>) }`
with `eval(&self) -> i64` and `Display` printing fully parenthesized `(1 + (2 * 3))`.

**What to check:** no explicit `*`/`&**` needed in `eval` (auto-deref); `write!(f, "({a} + {b})")`
uses the inner `Display` recursively; you can say what `size_of::<Expr>()` is and why (24).

<details><summary>Reference solution</summary>

```rust
use std::fmt;

pub enum Expr {
    Num(i64),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
}

impl Expr {
    pub fn eval(&self) -> i64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Add(a, b) => a.eval() + b.eval(),
            Expr::Mul(a, b) => a.eval() * b.eval(),
            Expr::Neg(e) => -e.eval(),
        }
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Num(n) => write!(f, "{n}"),
            Expr::Add(a, b) => write!(f, "({a} + {b})"),
            Expr::Mul(a, b) => write!(f, "({a} * {b})"),
            Expr::Neg(e) => write!(f, "-{e}"),
        }
    }
}

#[test]
fn d1() {
    use Expr::*;
    let e = Add(Box::new(Num(1)), Box::new(Mul(Box::new(Num(2)), Box::new(Num(3)))));
    assert_eq!(e.eval(), 7);
    assert_eq!(e.to_string(), "(1 + (2 * 3))");
    assert_eq!(std::mem::size_of::<Expr>(), 24);
}
```
</details>

---

## D2 — `Rc`/`Weak` count flash-cards (5 min)

Without running anything, write down `(strong, weak)` after each line, then write a test that
asserts all of them.

```text
let a = Rc::new(1);          // (1)
let b = Rc::clone(&a);       // (2)
let w = Rc::downgrade(&a);   // (3)
let c = a;                   // (4) move
drop(b);                     // (5)
let u = w.upgrade();         // (6) u: Option<Rc<i32>>
drop(u); drop(c);            // (7) -> what does w.upgrade() return?
```

**What to check:** a move doesn't change counts; `upgrade` creates a *strong* ref; after the last
strong ref drops, `w.strong_count() == 0` and `upgrade()` is `None`.

<details><summary>Reference solution</summary>

```rust
use std::rc::Rc;

#[test]
fn d2() {
    let a = Rc::new(1);
    assert_eq!((Rc::strong_count(&a), Rc::weak_count(&a)), (1, 0));
    let b = Rc::clone(&a);
    assert_eq!((Rc::strong_count(&a), Rc::weak_count(&a)), (2, 0));
    let w = Rc::downgrade(&a);
    assert_eq!((Rc::strong_count(&a), Rc::weak_count(&a)), (2, 1));
    let c = a; // move: no change
    assert_eq!((Rc::strong_count(&c), Rc::weak_count(&c)), (2, 1));
    drop(b);
    assert_eq!((Rc::strong_count(&c), Rc::weak_count(&c)), (1, 1));
    let u = w.upgrade();
    assert_eq!((Rc::strong_count(&c), Rc::weak_count(&c)), (2, 1));
    drop(u);
    drop(c);
    assert_eq!(w.strong_count(), 0);
    assert!(w.upgrade().is_none());
}
```
</details>

---

## D3 — Shared clicker (5 min)

`Counter` owns `Rc<Cell<u64>>`; `counter.clicker(step) -> Clicker` shares it; `Clicker::click(&self)`
adds `step`; `Counter::value(&self)`; `Counter::handles(&self) -> usize` (strong count).

**What to check:** `Rc::clone(&self.count)` spelling; `click` takes `&self`; you can explain why
`Cell` (not `RefCell`) is right for a `u64`.

<details><summary>Reference solution</summary>

```rust
use std::cell::Cell;
use std::rc::Rc;

pub struct Counter { count: Rc<Cell<u64>> }
pub struct Clicker { count: Rc<Cell<u64>>, step: u64 }

impl Counter {
    pub fn new() -> Self { Counter { count: Rc::new(Cell::new(0)) } }
    pub fn clicker(&self, step: u64) -> Clicker {
        Clicker { count: Rc::clone(&self.count), step }
    }
    pub fn value(&self) -> u64 { self.count.get() }
    pub fn handles(&self) -> usize { Rc::strong_count(&self.count) }
}

impl Clicker {
    pub fn click(&self) { self.count.set(self.count.get() + self.step); }
}

#[test]
fn d3() {
    let c = Counter::new();
    let a = c.clicker(1);
    let b = c.clicker(10);
    a.click();
    b.click();
    assert_eq!(c.value(), 11);
    assert_eq!(c.handles(), 3);
    drop(a);
    assert_eq!(c.handles(), 2);
}
```
</details>

---

## D4 — Memoized `fib` behind `&self` (8 min)

`Memo { cache: RefCell<HashMap<u64, u64>>, calls: Cell<u64> }`, with `fib(&self, n) -> u64`
computing each `n` once. Then add `try_label_rename(&self) -> bool` using `try_borrow_mut` on a
`RefCell<String>`.

**What to check:** no guard alive across the recursive calls (look up, release, compute,
re-borrow to insert); `calls == n + 1` after `fib(n)` on a fresh memo.

<details><summary>Reference solution</summary>

```rust
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

#[derive(Default)]
pub struct Memo {
    cache: RefCell<HashMap<u64, u64>>,
    calls: Cell<u64>,
    label: RefCell<String>,
}

impl Memo {
    pub fn fib(&self, n: u64) -> u64 {
        if let Some(&v) = self.cache.borrow().get(&n) {
            return v;
        } // guard gone
        self.calls.set(self.calls.get() + 1);
        let v = if n < 2 { n } else { self.fib(n - 1) + self.fib(n - 2) };
        self.cache.borrow_mut().insert(n, v);
        v
    }

    pub fn try_rename(&self, new: &str) -> bool {
        match self.label.try_borrow_mut() {
            Ok(mut l) => {
                *l = new.to_string();
                true
            }
            Err(_) => false,
        }
    }
}

#[test]
fn d4() {
    let m = Memo::default();
    assert_eq!(m.fib(50), 12_586_269_025);
    assert_eq!(m.calls.get(), 51);
    let _reader = m.label.borrow();
    assert!(!m.try_rename("x"));
}
```
</details>

---

## D5 — `Cow` escape + clamp (8 min)

`escape(s: &str) -> Cow<'_, str>` replacing `<` `>` `&`, borrowed when clean; and
`clamp_all(v: &[i32], lo, hi) -> Cow<'_, [i32]>` using `to_mut()`.

**What to check:** scan first, allocate once with a capacity guess, copy the clean prefix with one
`push_str`; tests assert `matches!(r, Cow::Borrowed(_))` for clean input.

<details><summary>Reference solution</summary>

```rust
use std::borrow::Cow;

pub fn escape(s: &str) -> Cow<'_, str> {
    let Some(i) = s.find(['<', '>', '&']) else {
        return Cow::Borrowed(s);
    };
    let mut out = String::with_capacity(s.len() + 16);
    out.push_str(&s[..i]);
    for c in s[i..].chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

pub fn clamp_all(v: &[i32], lo: i32, hi: i32) -> Cow<'_, [i32]> {
    let mut out = Cow::Borrowed(v);
    for (i, &x) in v.iter().enumerate() {
        let c = x.clamp(lo, hi);
        if c != x {
            out.to_mut()[i] = c; // clones once, on the first change
        }
    }
    out
}

#[test]
fn d5() {
    assert!(matches!(escape("plain"), Cow::Borrowed("plain")));
    assert_eq!(escape("a<b&c"), "a&lt;b&amp;c");
    assert!(matches!(clamp_all(&[1, 2], 0, 5), Cow::Borrowed(_)));
    assert_eq!(&*clamp_all(&[-1, 2, 9], 0, 5), &[0, 2, 5]);
}
```
</details>

---

## D6 — Initialize once (6 min)

A `static CONFIG: OnceLock<Config>` with `init(c) -> Result<(), Config>` and `config() -> &'static Config`
(default if unset); a `static PRIMES: LazyLock<Vec<u32>>` of primes below 100; a struct
`Doc { text: String, words: OnceCell<usize> }` with `word_count(&self)`.

**What to check:** which ones are `Sync` and why `static X: OnceCell<_>` is rejected; `set`
returns the rejected value.

<details><summary>Reference solution</summary>

```rust
use std::cell::OnceCell;
use std::sync::{LazyLock, OnceLock};

#[derive(Debug, Default, PartialEq)]
pub struct Config { pub workers: usize }

static CONFIG: OnceLock<Config> = OnceLock::new();
pub fn init(c: Config) -> Result<(), Config> { CONFIG.set(c) }
pub fn config() -> &'static Config { CONFIG.get_or_init(Config::default) }

static PRIMES: LazyLock<Vec<u32>> =
    LazyLock::new(|| (2..100).filter(|n| (2..*n).all(|d| n % d != 0)).collect());

pub struct Doc { text: String, words: OnceCell<usize> }
impl Doc {
    pub fn word_count(&self) -> usize {
        *self.words.get_or_init(|| self.text.split_whitespace().count())
    }
}

#[test]
fn d6() {
    assert!(init(Config { workers: 8 }).is_ok());
    assert_eq!(init(Config { workers: 1 }), Err(Config { workers: 1 }));
    assert_eq!(config().workers, 8);
    assert_eq!(PRIMES.len(), 25);
    let d = Doc { text: "a b c".into(), words: OnceCell::new() };
    assert_eq!(d.word_count(), 3);
}
```
</details>

---

## D7 — `Defer` + drop order (8 min)

Write `Defer<F: FnOnce()>` (runs `f` on drop unless `cancel()`ed). Then, *before running it*,
write the expected log for: `let a = N("a"); let p = (N("p0"), N("p1")); let _ = N("tmp"); let b = N("b"); drop(a);`
where `N` pushes its name into a shared log on drop.

**What to check:** `Option<F>` + `take()` in `drop`; `cancel(mut self)` sets `None`; expected log
`tmp, a, b, p0, p1`.

<details><summary>Reference solution</summary>

```rust
use std::cell::RefCell;
use std::rc::Rc;

pub struct Defer<F: FnOnce()> { f: Option<F> }
impl<F: FnOnce()> Defer<F> {
    pub fn new(f: F) -> Self { Defer { f: Some(f) } }
    pub fn cancel(mut self) { self.f = None; }
}
impl<F: FnOnce()> Drop for Defer<F> {
    fn drop(&mut self) {
        if let Some(f) = self.f.take() { f() }
    }
}

struct N(&'static str, Rc<RefCell<Vec<&'static str>>>);
impl Drop for N {
    fn drop(&mut self) { self.1.borrow_mut().push(self.0); }
}

#[test]
fn d7() {
    let log = Rc::new(RefCell::new(Vec::new()));
    {
        let a = N("a", Rc::clone(&log));
        let _p = (N("p0", Rc::clone(&log)), N("p1", Rc::clone(&log)));
        let _ = N("tmp", Rc::clone(&log));
        let _b = N("b", Rc::clone(&log));
        drop(a);
    }
    assert_eq!(*log.borrow(), ["tmp", "a", "b", "p0", "p1"]);

    let ran = Rc::new(RefCell::new(0));
    let r = Rc::clone(&ran);
    drop(Defer::new(move || *r.borrow_mut() += 1));
    let r = Rc::clone(&ran);
    Defer::new(move || *r.borrow_mut() += 1).cancel();
    assert_eq!(*ran.borrow(), 1);
}
```
</details>

---

## D8 — `Stack<T>` core (10 min)

`Stack<T> { head: Option<Box<Node<T>>> }` with `push`, `pop`, `peek`, `peek_mut`, and an
iterative `Drop`. Test with 1,000,000 elements.

**What to check:** `take()` everywhere you'd want to move out of `self.head`; `as_ref`/`as_mut`
for peeks; the drop loop detaches `next` before the node dies.

<details><summary>Reference solution</summary>

```rust
pub struct Stack<T> { head: Link<T> }
type Link<T> = Option<Box<Node<T>>>;
struct Node<T> { elem: T, next: Link<T> }

impl<T> Stack<T> {
    pub fn new() -> Self { Stack { head: None } }
    pub fn push(&mut self, elem: T) {
        self.head = Some(Box::new(Node { elem, next: self.head.take() }));
    }
    pub fn pop(&mut self) -> Option<T> {
        self.head.take().map(|n| {
            self.head = n.next;
            n.elem
        })
    }
    pub fn peek(&self) -> Option<&T> { self.head.as_ref().map(|n| &n.elem) }
    pub fn peek_mut(&mut self) -> Option<&mut T> { self.head.as_mut().map(|n| &mut n.elem) }
}

impl<T> Drop for Stack<T> {
    fn drop(&mut self) {
        let mut cur = self.head.take();
        while let Some(mut n) = cur {
            cur = n.next.take();
        }
    }
}

#[test]
fn d8() {
    let mut s = Stack::new();
    s.push(1);
    s.push(2);
    *s.peek_mut().unwrap() = 20;
    assert_eq!(s.peek(), Some(&20));
    assert_eq!(s.pop(), Some(20));
    assert_eq!(s.pop(), Some(1));
    assert_eq!(s.pop(), None);
    let mut big = Stack::new();
    for i in 0..1_000_000 { big.push(i); }
    drop(big); // must not overflow
}
```
</details>

---

## D9 — `Stack<T>` iterators (12 min)

On top of D8 (retype it, it's practice): `into_iter()`, `iter()`, `iter_mut()`, plus
`IntoIterator for &Stack<T>` and `for &mut Stack<T>`.

**What to check:** `Iter` holds `Option<&'a Node<T>>` and uses `map` (it's `Copy`); `IterMut`
must `take()` (not `Copy`); built from `as_deref()` / `as_deref_mut()`.

<details><summary>Reference solution</summary>

```rust
pub struct Stack<T> { head: Option<Box<Node<T>>> }
struct Node<T> { elem: T, next: Option<Box<Node<T>>> }

impl<T> Stack<T> {
    pub fn push(&mut self, elem: T) {
        self.head = Some(Box::new(Node { elem, next: self.head.take() }));
    }
    pub fn pop(&mut self) -> Option<T> {
        self.head.take().map(|n| { self.head = n.next; n.elem })
    }
    pub fn iter(&self) -> Iter<'_, T> { Iter { next: self.head.as_deref() } }
    pub fn iter_mut(&mut self) -> IterMut<'_, T> { IterMut { next: self.head.as_deref_mut() } }
}

pub struct IntoIter<T>(Stack<T>);
impl<T> Iterator for IntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> { self.0.pop() }
}
impl<T> IntoIterator for Stack<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;
    fn into_iter(self) -> IntoIter<T> { IntoIter(self) }
}

pub struct Iter<'a, T> { next: Option<&'a Node<T>> }
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        self.next.map(|n| { self.next = n.next.as_deref(); &n.elem })
    }
}
impl<'a, T> IntoIterator for &'a Stack<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> { self.iter() }
}

pub struct IterMut<'a, T> { next: Option<&'a mut Node<T>> }
impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;
    fn next(&mut self) -> Option<&'a mut T> {
        self.next.take().map(|n| { self.next = n.next.as_deref_mut(); &mut n.elem })
    }
}
impl<'a, T> IntoIterator for &'a mut Stack<T> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;
    fn into_iter(self) -> IterMut<'a, T> { self.iter_mut() }
}

#[test]
fn d9() {
    let mut s = Stack { head: None };
    for i in 1..=3 { s.push(i); }
    for x in &mut s { *x *= 10; }
    assert_eq!((&s).into_iter().copied().collect::<Vec<_>>(), [30, 20, 10]);
    assert_eq!(s.into_iter().collect::<Vec<_>>(), [30, 20, 10]);
}
```
</details>

---

## D10 — BST with a cursor (15 min)

`BstSet<T: Ord>` with iterative `insert(&mut self, T) -> bool`, `contains(&self, &T) -> bool`,
and a sorted borrowing `iter()` built on an explicit stack.

**What to check:** `let mut cur = &mut self.root; while let Some(node) = cur { cur = match ... }`
then `*cur = Some(..)`; the in-order iterator's `push_left`; no recursion anywhere.

<details><summary>Reference solution</summary>

```rust
use std::cmp::Ordering;

type Link<T> = Option<Box<Node<T>>>;
struct Node<T> { value: T, left: Link<T>, right: Link<T> }
pub struct BstSet<T> { root: Link<T> }

impl<T: Ord> BstSet<T> {
    pub fn new() -> Self { BstSet { root: None } }

    pub fn insert(&mut self, value: T) -> bool {
        let mut cur = &mut self.root;
        while let Some(node) = cur {
            cur = match value.cmp(&node.value) {
                Ordering::Less => &mut node.left,
                Ordering::Greater => &mut node.right,
                Ordering::Equal => return false,
            };
        }
        *cur = Some(Box::new(Node { value, left: None, right: None }));
        true
    }

    pub fn contains(&self, value: &T) -> bool {
        let mut cur = &self.root;
        while let Some(node) = cur {
            cur = match value.cmp(&node.value) {
                Ordering::Less => &node.left,
                Ordering::Greater => &node.right,
                Ordering::Equal => return true,
            };
        }
        false
    }

    pub fn iter(&self) -> Iter<'_, T> {
        let mut it = Iter { stack: Vec::new() };
        it.push_left(self.root.as_deref());
        it
    }
}

pub struct Iter<'a, T> { stack: Vec<&'a Node<T>> }
impl<'a, T> Iter<'a, T> {
    fn push_left(&mut self, mut n: Option<&'a Node<T>>) {
        while let Some(node) = n {
            self.stack.push(node);
            n = node.left.as_deref();
        }
    }
}
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        let node = self.stack.pop()?;
        self.push_left(node.right.as_deref());
        Some(&node.value)
    }
}

#[test]
fn d10() {
    let mut s = BstSet::new();
    for x in [5, 2, 8, 1, 9, 3] { assert!(s.insert(x)); }
    assert!(!s.insert(5));
    assert!(s.contains(&3) && !s.contains(&4));
    assert_eq!(s.iter().copied().collect::<Vec<_>>(), [1, 2, 3, 5, 8, 9]);
}
```
</details>

(Stretch: add the iterative `Drop` with an explicit `Vec<Box<Node<T>>>` stack. Test it on a
degenerate tree built from 50,000 *sorted* inserts. Each insert walks the whole spine, so
building it is O(n²): run that test with `--release` or `-O`.)

---

## D11 — Tree with `Weak` parents (10 min)

`TreeNode { value: String, parent: RefCell<Weak<TreeNode>>, children: RefCell<Vec<Rc<TreeNode>>> }`
with `new(&str) -> Rc<TreeNode>`, `add_child(parent: &Rc<TreeNode>, child: Rc<TreeNode>)`,
and `path_to_root(&Rc<TreeNode>) -> Vec<String>`. Prove no leak: after dropping the root, a
`Weak` to a leaf can't upgrade.

**What to check:** parent edge is `Weak` (downgrade), child edges are `Rc`; `add_child` is an
associated function because it needs `&Rc<Self>`.

<details><summary>Reference solution</summary>

```rust
use std::cell::RefCell;
use std::rc::{Rc, Weak};

pub struct TreeNode {
    pub value: String,
    parent: RefCell<Weak<TreeNode>>,
    children: RefCell<Vec<Rc<TreeNode>>>,
}

impl TreeNode {
    pub fn new(value: &str) -> Rc<TreeNode> {
        Rc::new(TreeNode {
            value: value.into(),
            parent: RefCell::new(Weak::new()),
            children: RefCell::new(Vec::new()),
        })
    }

    pub fn add_child(parent: &Rc<TreeNode>, child: Rc<TreeNode>) {
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(child);
    }

    pub fn path_to_root(node: &Rc<TreeNode>) -> Vec<String> {
        let mut out = vec![node.value.clone()];
        let mut cur = node.parent.borrow().upgrade();
        while let Some(n) = cur {
            out.push(n.value.clone());
            cur = n.parent.borrow().upgrade();
        }
        out
    }
}

#[test]
fn d11() {
    let root = TreeNode::new("root");
    let mid = TreeNode::new("mid");
    let leaf = TreeNode::new("leaf");
    TreeNode::add_child(&root, Rc::clone(&mid));
    TreeNode::add_child(&mid, Rc::clone(&leaf));
    assert_eq!(TreeNode::path_to_root(&leaf), ["leaf", "mid", "root"]);
    let w = Rc::downgrade(&leaf);
    drop((root, mid, leaf));
    assert!(w.upgrade().is_none()); // whole tree freed
}
```
</details>

---

## D12 — Arena graph (15 min)

`Graph { nodes: Vec<String>, edges: Vec<Vec<usize>> }` with `add_node(&str) -> usize`,
`add_edge(a, b)`, `bfs_path(from, to) -> Option<Vec<usize>>`, and `topo() -> Option<Vec<usize>>`
(Kahn; `None` on a cycle).

**What to check:** `VecDeque` for BFS; `prev: Vec<Option<usize>>` to rebuild the path;
in-degree array for Kahn; cycles are just data, with no ownership trouble.

<details><summary>Reference solution</summary>

```rust
use std::collections::VecDeque;

#[derive(Default)]
pub struct Graph { nodes: Vec<String>, edges: Vec<Vec<usize>> }

impl Graph {
    pub fn add_node(&mut self, name: &str) -> usize {
        self.nodes.push(name.to_string());
        self.edges.push(Vec::new());
        self.nodes.len() - 1
    }

    pub fn add_edge(&mut self, a: usize, b: usize) { self.edges[a].push(b); }

    pub fn bfs_path(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut prev = vec![None; self.nodes.len()];
        let mut seen = vec![false; self.nodes.len()];
        let mut q = VecDeque::from([from]);
        seen[from] = true;
        while let Some(n) = q.pop_front() {
            if n == to {
                let mut path: Vec<usize> = std::iter::successors(Some(to), |&x| prev[x]).collect();
                path.reverse();
                return Some(path);
            }
            for &m in &self.edges[n] {
                if !seen[m] {
                    seen[m] = true;
                    prev[m] = Some(n);
                    q.push_back(m);
                }
            }
        }
        None
    }

    pub fn topo(&self) -> Option<Vec<usize>> {
        let mut indeg = vec![0; self.nodes.len()];
        for out in &self.edges {
            for &m in out { indeg[m] += 1; }
        }
        let mut q: VecDeque<usize> = (0..self.nodes.len()).filter(|&i| indeg[i] == 0).collect();
        let mut order = Vec::new();
        while let Some(n) = q.pop_front() {
            order.push(n);
            for &m in &self.edges[n] {
                indeg[m] -= 1;
                if indeg[m] == 0 { q.push_back(m); }
            }
        }
        (order.len() == self.nodes.len()).then_some(order)
    }
}

#[test]
fn d12() {
    let mut g = Graph::default();
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|n| g.add_node(n));
    g.add_edge(a, b);
    g.add_edge(b, c);
    g.add_edge(a, d);
    g.add_edge(d, c);
    assert_eq!(g.bfs_path(a, c).unwrap().len(), 3);
    assert_eq!(g.topo().unwrap()[0], a);
    g.add_edge(c, a);
    assert!(g.topo().is_none());
}
```
</details>

---

## D13 — `MyRefCell` on `UnsafeCell` (15 min)

`MyRefCell<T> { value: UnsafeCell<T>, state: Cell<isize> }` with `try_borrow`, `try_borrow_mut`,
guards `MyRef`/`MyRefMut` implementing `Deref`(/`DerefMut`) and `Drop`. Write a `// SAFETY:`
comment for every `unsafe`.

**What to check:** `state` rules (0 free, `n > 0` readers, `-1` writer); guards restore state in
`Drop`; returned references tied to the guard's borrow. Bonus: run under Miri.

<details><summary>Reference solution</summary>

```rust
use std::cell::{Cell, UnsafeCell};
use std::ops::{Deref, DerefMut};

pub struct MyRefCell<T> { value: UnsafeCell<T>, state: Cell<isize> }
pub struct MyRef<'a, T> { cell: &'a MyRefCell<T> }
pub struct MyRefMut<'a, T> { cell: &'a MyRefCell<T> }

impl<T> MyRefCell<T> {
    pub fn new(v: T) -> Self { MyRefCell { value: UnsafeCell::new(v), state: Cell::new(0) } }
    pub fn try_borrow(&self) -> Option<MyRef<'_, T>> {
        let s = self.state.get();
        if s < 0 { return None; }
        self.state.set(s + 1);
        Some(MyRef { cell: self })
    }
    pub fn try_borrow_mut(&self) -> Option<MyRefMut<'_, T>> {
        if self.state.get() != 0 { return None; }
        self.state.set(-1);
        Some(MyRefMut { cell: self })
    }
}

impl<T> Deref for MyRef<'_, T> {
    type Target = T;
    // SAFETY: state > 0 while this guard lives, so no &mut T can be created.
    fn deref(&self) -> &T { unsafe { &*self.cell.value.get() } }
}
impl<T> Drop for MyRef<'_, T> {
    fn drop(&mut self) { self.cell.state.set(self.cell.state.get() - 1); }
}

impl<T> Deref for MyRefMut<'_, T> {
    type Target = T;
    // SAFETY: state == -1: this guard is the only accessor.
    fn deref(&self) -> &T { unsafe { &*self.cell.value.get() } }
}
impl<T> DerefMut for MyRefMut<'_, T> {
    // SAFETY: as above; the &mut is tied to &mut self, so it can't alias other borrows of the guard.
    fn deref_mut(&mut self) -> &mut T { unsafe { &mut *self.cell.value.get() } }
}
impl<T> Drop for MyRefMut<'_, T> {
    fn drop(&mut self) { self.cell.state.set(0); }
}

#[test]
fn d13() {
    let c = MyRefCell::new(vec![1]);
    {
        let r1 = c.try_borrow().unwrap();
        let _r2 = c.try_borrow().unwrap();
        assert!(c.try_borrow_mut().is_none());
        assert_eq!(r1.len(), 1);
    }
    c.try_borrow_mut().unwrap().push(2);
    assert_eq!(*c.try_borrow().unwrap(), [1, 2]);
}
```
</details>

---

## D14 — Observer bus with `Weak` (10 min)

`EventBus { subs: RefCell<Vec<Weak<dyn Observer>>> }` with `subscribe<O: Observer + 'static>(&self, &Rc<O>)`
and `publish(&self, &str) -> usize` that prunes dead observers and does **not** hold the
`RefCell` guard while calling `notify`.

**What to check:** `let w: Weak<O> = Rc::downgrade(o);` then push (unsized coercion happens at
the push); two-phase publish (snapshot strong handles, drop guard, then notify).

<details><summary>Reference solution</summary>

```rust
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub trait Observer { fn notify(&self, event: &str); }

#[derive(Default)]
pub struct EventBus { subs: RefCell<Vec<Weak<dyn Observer>>> }

impl EventBus {
    pub fn subscribe<O: Observer + 'static>(&self, o: &Rc<O>) {
        let w: Weak<O> = Rc::downgrade(o);
        self.subs.borrow_mut().push(w); // Weak<O> -> Weak<dyn Observer>
    }

    pub fn publish(&self, event: &str) -> usize {
        let live: Vec<Rc<dyn Observer>> = {
            let mut subs = self.subs.borrow_mut();
            subs.retain(|w| w.strong_count() > 0);
            subs.iter().filter_map(Weak::upgrade).collect()
        }; // guard dropped before calling out
        for o in &live { o.notify(event); }
        live.len()
    }
}

#[derive(Default)]
struct Count(Cell<u32>);
impl Observer for Count {
    fn notify(&self, _: &str) { self.0.set(self.0.get() + 1); }
}

#[test]
fn d14() {
    let bus = EventBus::default();
    let a = Rc::new(Count::default());
    let b = Rc::new(Count::default());
    bus.subscribe(&a);
    bus.subscribe(&b);
    assert_eq!(bus.publish("x"), 2);
    drop(b);
    assert_eq!(bus.publish("y"), 1);
    assert_eq!(a.0.get(), 2);
    assert_eq!(bus.subs.borrow().len(), 1); // pruned
}
```
</details>
