# 14 — Visitor vs enum `match`, and the expression problem

Every program with a tree-shaped data type (an AST, a DOM, a file system, a regex) eventually needs several operations over it: evaluate, print, simplify, count, lint. Languages with classes reach for the Visitor pattern. Rust has sum types and exhaustive `match`, which make most of Visitor unnecessary, but the underlying tension (the "expression problem") is still real. Read this after [project 05 (exprkit)](../projects/05-exprkit.md) and again after [project 13 (lexkit)](../projects/13-lexkit.md) and [project 28 (rex)](../projects/28-rex.md), when you have two or three operations over one AST and wonder how to organise them.

## The problem

You have an expression tree and you keep adding things to it. Last week you added `eval`. This week product wants a pretty-printer, next week a constant folder. At the same time somebody wants a `Neg` node. Which axis grows: the **operations** or the **node kinds**? The answer decides the whole design, and it is the expression problem: with plain data and functions you can add operations freely but adding a variant touches every function; with objects and methods you can add a type freely but adding an operation touches every class.

```rust
// The shape of the pain, in the data-first world: one function per operation,
// each of which must know every variant.
enum Expr { Num(f64), Add(Box<Expr>, Box<Expr>) }

fn eval(e: &Expr) -> f64 {
    match e { Expr::Num(n) => *n, Expr::Add(a, b) => eval(a) + eval(b) }
}
fn show(e: &Expr) -> String {
    match e { Expr::Num(n) => n.to_string(), Expr::Add(a, b) => format!("({} + {})", show(a), show(b)) }
}
fn main() {
    let e = Expr::Add(Box::new(Expr::Num(1.0)), Box::new(Expr::Num(2.0)));
    println!("{} = {}", show(&e), eval(&e));
}
```

## The tempting-but-wrong version

Arriving from Java or C++, you write the Gang-of-Four Visitor: a `Visitor` trait with one method per node kind, and an `accept` method on every node doing double dispatch. The first attempt usually makes `accept` generic over the visitor so the visitor can return different result types. That is the first wall:

```rust,compile_fail
// error[E0038]: the trait `Node` is not dyn compatible
trait Visitor { fn num(&mut self, n: f64); }
trait Node {
    fn accept<V: Visitor>(&self, v: &mut V); // generic method: no vtable slot possible
}
struct Num(f64);
impl Node for Num { fn accept<V: Visitor>(&self, v: &mut V) { v.num(self.0) } }

fn main() {
    let tree: Vec<Box<dyn Node>> = vec![Box::new(Num(1.0))];
}
```

A generic method needs one machine-code copy per `V`, so it cannot live in a vtable. The usual fix is `&mut dyn Visitor`, and then the visitor cannot return a value, so every visitor smuggles its result out through `&mut self` fields:

```rust
trait Visitor {
    fn num(&mut self, n: f64);
    fn add(&mut self, l: &dyn Node, r: &dyn Node);
}
trait Node { fn accept(&self, v: &mut dyn Visitor); }

struct Num(f64);
struct Add(Box<dyn Node>, Box<dyn Node>);
impl Node for Num { fn accept(&self, v: &mut dyn Visitor) { v.num(self.0) } }
impl Node for Add { fn accept(&self, v: &mut dyn Visitor) { v.add(&*self.0, &*self.1) } }

// "Return value" has to live in the visitor's state: a stack machine in disguise.
struct Eval { stack: Vec<f64> }
impl Visitor for Eval {
    fn num(&mut self, n: f64) { self.stack.push(n); }
    fn add(&mut self, l: &dyn Node, r: &dyn Node) {
        l.accept(self);
        r.accept(self);
        let (b, a) = (self.stack.pop().unwrap(), self.stack.pop().unwrap());
        self.stack.push(a + b);
    }
}

fn main() {
    let tree = Add(Box::new(Num(1.0)), Box::new(Num(2.0)));
    let mut ev = Eval { stack: vec![] };
    tree.accept(&mut ev);
    println!("{:?}", ev.stack); // [3.0]
}
```

What is wrong with this, concretely:

- **No return values, no early exit, no borrowed results.** The `stack: Vec<f64>` is mutable state that can be left inconsistent (pop on empty = panic).
- **Every node is a heap allocation behind a vtable**, so a pass is a chain of pointer chases with indirect calls the optimizer cannot inline.
- **No pattern matching across levels.** You cannot say "an `Add` whose right child is `Num(0)`" without calling `accept` with a throwaway visitor to peek at the child.
- You gave up the compiler's best feature: nothing tells you when a visitor forgot a node kind (a default-empty method compiles silently).

## The idiomatic Rust version

When the set of node kinds is **closed** (you own the language), model it as an `enum`. Operations are plain functions or methods with an exhaustive `match`. Multi-level patterns and by-value rewrites come for free:

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
}
use Expr::*;

pub fn num(n: f64) -> Expr { Num(n) }
pub fn add(a: Expr, b: Expr) -> Expr { Add(Box::new(a), Box::new(b)) }
pub fn mul(a: Expr, b: Expr) -> Expr { Mul(Box::new(a), Box::new(b)) }
pub fn neg(a: Expr) -> Expr { Neg(Box::new(a)) }

impl Expr {
    pub fn eval(&self) -> f64 {
        match self {
            Num(n) => *n,
            Neg(e) => -e.eval(),
            Add(a, b) => a.eval() + b.eval(),
            Mul(a, b) => a.eval() * b.eval(),
        }
    }

    pub fn show(&self) -> String {
        match self {
            Num(n) => n.to_string(),
            Neg(e) => format!("-{}", e.show()),
            Add(a, b) => format!("({} + {})", a.show(), b.show()),
            Mul(a, b) => format!("({} * {})", a.show(), b.show()),
        }
    }

    // Takes self by value: nodes are moved, not cloned. Matching on a tuple of
    // already-simplified children lets one arm look two levels deep, which a
    // GoF visitor cannot do.
    pub fn simplify(self) -> Expr {
        match self {
            Add(a, b) => match (a.simplify(), b.simplify()) {
                (Num(x), Num(y)) => Num(x + y),
                (Num(z), e) | (e, Num(z)) if z == 0.0 => e,
                (a, b) => add(a, b),
            },
            Mul(a, b) => match (a.simplify(), b.simplify()) {
                (Num(x), Num(y)) => Num(x * y),
                (Num(z), _) | (_, Num(z)) if z == 0.0 => Num(0.0),
                (Num(o), e) | (e, Num(o)) if o == 1.0 => e,
                (a, b) => mul(a, b),
            },
            Neg(e) => match e.simplify() {
                Num(n) => Num(-n),
                Neg(inner) => *inner, // --x == x
                e => neg(e),
            },
            n @ Num(_) => n,
        }
    }
}

fn main() {
    let e = add(mul(num(1.0), num(7.0)), add(num(0.0), neg(neg(num(3.0)))));
    println!("{} = {}", e.show(), e.eval());
    println!("{}", e.simplify().show());
}
```

Running it prints `((1 * 7) + (0 + --3)) = 10` and then `10`.

### Folding: write the recursion once

For many pure bottom-up operations the recursion is repeated boilerplate. Separate "how to descend" from "what to compute at each node" with a *fold*: a generic traversal that replaces each node's children with their results, plus a one-layer enum that is generic over the child type.

```rust
#[derive(Debug)]
pub enum Expr { Num(f64), Neg(Box<Expr>), Add(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>) }

/// One layer of Expr whose children have already been replaced by `T`.
pub enum Layer<T> { Num(f64), Neg(T), Add(T, T), Mul(T, T) }

impl Expr {
    /// Bottom-up fold. `alg` sees one node whose children are already results.
    pub fn fold<T>(&self, alg: &mut impl FnMut(Layer<T>) -> T) -> T {
        let layer = match self {
            Expr::Num(n) => Layer::Num(*n),
            Expr::Neg(e) => Layer::Neg(e.fold(alg)),
            Expr::Add(a, b) => { let (a, b) = (a.fold(alg), b.fold(alg)); Layer::Add(a, b) }
            Expr::Mul(a, b) => { let (a, b) = (a.fold(alg), b.fold(alg)); Layer::Mul(a, b) }
        };
        alg(layer)
    }
}

fn main() {
    use Expr::*;
    let e = Add(Box::new(Num(2.0)), Box::new(Mul(Box::new(Num(3.0)), Box::new(Neg(Box::new(Num(4.0)))))));
    let value = e.fold(&mut |l| match l {
        Layer::Num(n) => n, Layer::Neg(x) => -x, Layer::Add(a, b) => a + b, Layer::Mul(a, b) => a * b,
    });
    let depth = e.fold(&mut |l| match l {
        Layer::Num(_) => 1usize, Layer::Neg(x) => 1 + x,
        Layer::Add(a, b) | Layer::Mul(a, b) => 1 + usize::max(a, b),
    });
    let text = e.fold(&mut |l| match l {
        Layer::Num(n) => n.to_string(), Layer::Neg(x) => format!("-{x}"),
        Layer::Add(a, b) => format!("({a} + {b})"), Layer::Mul(a, b) => format!("({a} * {b})"),
    });
    println!("{text} = {value}, depth {depth}"); // (2 + (3 * -4)) = -10, depth 4
}
```

### A walker with default methods, for "I only care about one node kind"

A lint that collects literals should not have to spell out the other three cases. The `syn::visit` style fits: a trait whose methods default to *walking* the children, and a free `walk_*` function that does the descent. You override only what you need.

```rust
pub enum Expr { Num(f64), Neg(Box<Expr>), Add(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>) }
use Expr::*;

pub trait Visit {
    fn visit_expr(&mut self, e: &Expr) { walk_expr(self, e) } // default: keep descending
    fn visit_num(&mut self, _n: f64) {}
}
pub fn walk_expr<V: Visit + ?Sized>(v: &mut V, e: &Expr) {
    match e {
        Num(n) => v.visit_num(*n),
        Neg(x) => v.visit_expr(x),
        Add(a, b) | Mul(a, b) => { v.visit_expr(a); v.visit_expr(b); }
    }
}

struct SumLiterals(f64);
impl Visit for SumLiterals {
    fn visit_num(&mut self, n: f64) { self.0 += n; } // everything else: inherited
}

fn main() {
    let e = Add(Box::new(Num(2.0)), Box::new(Neg(Box::new(Num(5.0)))));
    let mut s = SumLiterals(0.0);
    s.visit_expr(&e);
    println!("{}", s.0); // 7
}
```

Because `walk_expr` is generic (`V: Visit + ?Sized`), it works for both concrete visitors (monomorphized, inlinable) and `&mut dyn Visit` (when you need to store visitors in a list).

## Why this works in Rust

- **Exhaustive `match` is the compile-time checklist Visitor tried to be.** Add a variant and every `match` without a wildcard stops compiling:

```rust,compile_fail
// error[E0004]: non-exhaustive patterns: `&Expr::Mul(_, _)` not covered
enum Expr { Num(f64), Add(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>) }
fn eval(e: &Expr) -> f64 {
    match e {
        Expr::Num(n) => *n,
        Expr::Add(a, b) => eval(a) + eval(b),
    }
}
fn main() {}
```

  The compiler is your to-do list; a `_ =>` arm on your own enum turns it off.
- **Ownership makes by-value rewriting cheap.** `simplify(self)` moves boxed children out and reuses them; the arm `(Num(z), e) | (e, Num(z)) => e` returns an existing subtree without allocating. A visitor taking `&self` would have to clone.
- **Enums are laid out inline**: a tag plus the largest payload, no vtable pointer; the only allocation is the `Box` that makes the type finite.
- **Generics monomorphize the walker.** `walk_expr::<SumLiterals>` is compiled specially for that visitor, so `visit_num` can inline into the loop.

Measured on this machine (`rustc 1.101.0`, aarch64), for the `Expr` above and a trait-object node:

```rust
use std::mem::size_of;
#[allow(dead_code)]
enum Expr { Num(f64), Neg(Box<Expr>), Add(Box<Expr>, Box<Expr>), Mul(Box<Expr>, Box<Expr>) }
trait Node { fn eval(&self) -> f64; }
fn main() {
    println!("Expr           = {} bytes", size_of::<Expr>());
    println!("Box<dyn Node>  = {} bytes", size_of::<Box<dyn Node>>());
}
```

Output: `Expr = 24`, `Box<dyn Node> = 16` (data pointer plus vtable pointer). An enum tree node needs 24 bytes (tag plus two pointers); a `dyn` child costs 16 bytes of pointer *and* a separate allocation whose size is whatever the concrete type is.

## Variants and trade-offs

The decision is: **which axis grows, and who is allowed to grow it?**

| Approach | Add an operation | Add a node kind | Who can extend | Dispatch | Pick when |
|---|---|---|---|---|---|
| `enum` + `match` per operation | Write one function, touch nothing | Compiler lists every `match` to fix | Only the defining crate (closed) | Static, inlinable | You own the language (AST, bytecode, protocol messages). **Default choice.** |
| `enum` + `fold`/`Layer<T>` | One closure | Update `fold` and `Layer` once, then each algebra | Defining crate | Static | Many pure bottom-up passes |
| `Visit` trait with `walk_*` defaults | New impl; override only what you need | Add a method with a default; one `walk` arm | Anyone can add visitors; kinds closed | Static, or `dyn Visit` | Large ASTs with many partial passes (lints, collectors) |
| `trait Node` + `Box<dyn Node>` | Add a method; every impl must change (or give a default) | Write one `impl` | Anyone, even downstream crates (open) | Dynamic (vtable) | Plugins, user-defined node kinds, heterogeneous collections |
| `enum` with an `Ext(Box<dyn Custom>)` escape hatch | New function; `Ext` is opaque to it | Implement `Custom` outside | Hybrid | Mixed | Core language is fixed, but embedders add leaf kinds |

The hybrid is worth seeing, because it is how mature Rust projects settle the tension:

```rust
use std::fmt::Debug;

/// Downstream code implements this to add node kinds without touching Expr.
pub trait Custom: Debug {
    fn eval(&self) -> f64;
    fn show(&self) -> String;
}

#[derive(Debug)]
pub enum Expr {
    Num(f64),
    Add(Box<Expr>, Box<Expr>),
    Ext(Box<dyn Custom>), // the open door; every operation must decide what to do with it
}

impl Expr {
    pub fn eval(&self) -> f64 {
        match self {
            Expr::Num(n) => *n,
            Expr::Add(a, b) => a.eval() + b.eval(),
            Expr::Ext(c) => c.eval(),
        }
    }
    pub fn show(&self) -> String {
        match self {
            Expr::Num(n) => n.to_string(),
            Expr::Add(a, b) => format!("({} + {})", a.show(), b.show()),
            Expr::Ext(c) => c.show(),
        }
    }
}

#[derive(Debug)]
struct Square(Box<Expr>);
impl Custom for Square {
    fn eval(&self) -> f64 { let v = self.0.eval(); v * v }
    fn show(&self) -> String { format!("sq({})", self.0.show()) }
}

fn main() {
    let e = Expr::Add(Box::new(Expr::Num(1.0)), Box::new(Expr::Ext(Box::new(Square(Box::new(Expr::Num(3.0)))))));
    println!("{} = {}", e.show(), e.eval()); // (1 + sq(3)) = 10
}
```

Note the cost: every *new operation* (say `simplify`) now has to treat `Ext` as opaque or force a `fn simplify(&self)` into `Custom`. You moved the expression problem, you did not dissolve it. In the dyn-first world, put operations that every node must support in the trait and keep the trait small.

**When NOT to use the Visitor/walker trait:** with fewer than about three operations or with a small AST, `match` in each function is shorter and easier to read. Do not build a visitor framework before the third traversal. Do not use `dyn` nodes just because "extensibility is good": ask who the extender is. If it is you, in the same crate, the enum is a better answer and the compiler tracks what you forgot.

## Seen in the standard library

- **`Hash` + `Hasher` is the Visitor pattern.** The data structure knows how to walk itself (`Hash::hash`), the `Hasher` is the visitor that consumes primitives (`write_u32`, `write`). New hashers (operations) never touch your types, and `#[derive(Hash)]` writes the walk for you.
- **`Iterator::try_fold` / `ControlFlow`** give early exit from a walk, the thing GoF visitors lack.

```rust
use std::hash::{Hash, Hasher};
use std::ops::ControlFlow;

#[derive(Hash)]
struct Point { x: i32, y: i32 }

// A Hasher that is a "visitor" counting how many bytes the walk feeds it.
#[derive(Default)]
struct ByteCounter(usize);
impl Hasher for ByteCounter {
    fn finish(&self) -> u64 { self.0 as u64 }
    fn write(&mut self, bytes: &[u8]) { self.0 += bytes.len(); }
}

fn main() {
    let mut c = ByteCounter::default();
    Point { x: 1, y: 2 }.hash(&mut c);
    println!("bytes fed: {}", c.finish()); // 8

    // Early exit from a walk: stop at the first negative.
    let r = [3, 1, -4, 1, -5].iter().try_for_each(|&n| {
        if n < 0 { ControlFlow::Break(n) } else { ControlFlow::Continue(()) }
    });
    println!("{r:?}"); // Break(-4)
}
```

## Apply it

1. **Project 05 (exprkit), [../projects/05-exprkit.md](../projects/05-exprkit.md).** Your `differentiate` and `simplify` both recurse over `Expr`. Rewrite `eval`, `show` and a new `node_count` as three algebras over one `fold`, then try to write `simplify` the same way. Self-check: why does `simplify` fit `match` on `(a.simplify(), b.simplify())` better than a fold that only sees one layer? (Hint: what does the fold's algebra see of its grandchildren?)
2. **Project 13 (lexkit), [../projects/13-lexkit.md](../projects/13-lexkit.md).** Add a `Visit` trait with default `walk_*` functions for the AST your Pratt parser produces, then write a "used identifiers" collector overriding only one method. Self-check: when you add a new expression kind to the parser, which files fail to compile, and which silently keep working with a possibly wrong default?
3. **Project 28 (rex), [../projects/28-rex.md](../projects/28-rex.md).** The regex AST (`Literal`, `Concat`, `Alt`, `Star`, ...) is the classic closed set. Implement "compile to NFA" and "pretty-print back to a pattern" as two `match` functions, and then express "minimum match length" as a fold. Self-check: if a user wants to register custom character classes, which of the table's rows is the right extension mechanism, and what would `Ext` have to expose?

## Checklist

- Is the set of node kinds closed (I own it) or open (others add to it)? Did I choose the enum or the trait object accordingly?
- Do my `match` expressions on my own enums avoid `_ =>`, so adding a variant is a compile error and not a silent bug?
- Do my operations return values (functions, folds) instead of hiding the result in a visitor's mutable fields?
- If I have a visitor, does it use default methods plus `walk_*` so a pass overrides only what it cares about?
- If I used `dyn`, can I name the third party who extends it? If not, an enum was enough.
