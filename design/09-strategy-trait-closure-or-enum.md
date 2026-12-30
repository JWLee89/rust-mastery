# 09 — Strategy: trait, trait object, closure or enum?

Strategy means "make one step of an algorithm swappable": the sort order, the discount rule, the retry back-off. In an OOP language there is one encoding (an interface plus subclasses). Rust has four, and they differ in cost, in who may add new strategies, and in how much code you write. Read this after [project 07](../projects/07-graphlab.md) (edge weights and heuristics), [project 14](../projects/14-plugin-bus.md) (trait objects) and [project 31](../projects/31-raytrace.md) (the `dyn` versus `enum` measurement).

## The problem

A shop computes prices. Today there are two rules, a percentage discount and a flat coupon. Next month marketing wants "buy 3 get 1 free", and a customer's plugin wants its own rule. Whatever you build must (a) let callers choose a rule at runtime or compile time, (b) not force a heap allocation per call, and (c) say clearly who is allowed to add a rule.

```text
let total = cart.total(/* which rule? */);
```

The decision you are really making is "is the set of strategies open or closed, and is the choice made at compile time or at runtime?"

## The tempting-but-wrong version

The OOP transliteration: an interface, one class per rule, and a context object holding a boxed strategy that it may *reconfigure*. The first problem is not in the shape but in the details: a `Box<dyn Strategy>` stored in a struct that also lends itself out.

```rust,compile_fail E0502
trait Rule {
    fn apply(&self, base: u64) -> u64;
    fn name(&self) -> &str;
}
struct Pct(u64);
impl Rule for Pct {
    fn apply(&self, b: u64) -> u64 { b - b * self.0 / 100 }
    fn name(&self) -> &str { "pct" }
}

struct Cart {
    rule: Box<dyn Rule>,
    last_label: String,
}
impl Cart {
    fn label(&self) -> &str { self.rule.name() }
    fn set_rule(&mut self, r: Box<dyn Rule>) { self.rule = r; }
}

fn main() {
    let mut cart = Cart { rule: Box::new(Pct(10)), last_label: String::new() };
    let label = cart.label();            // borrows the whole cart
    cart.set_rule(Box::new(Pct(20)));    // error[E0502]: cannot borrow `cart` as mutable
    println!("{label}");
}
```

What is wrong here, beyond the borrow error (`label` borrows from the boxed rule, and `set_rule` would drop that rule while `label` is still alive, so the compiler is right):

- `Box<dyn Rule>` costs a heap allocation and a vtable call even when the rule is chosen once at start-up.
- The trait carries `name()` only because "interfaces have methods"; every new rule must implement it.
- You cannot clone, compare or print a `Box<dyn Rule>` without extra trait plumbing (`dyn_clone`-style boilerplate).
- Nothing records that the set was meant to be closed, so a `match` over "all rules" is impossible.

## The idiomatic Rust version

Pick the cheapest encoding that satisfies the open/closed requirement. Here are all four, applied to the same price rule, in one program.

```rust
// 1. Trait + generics: open set, static dispatch, zero-cost.
trait Rule { fn apply(&self, base: u64) -> u64; }
struct Pct(u64);
struct Flat(u64);
impl Rule for Pct  { fn apply(&self, b: u64) -> u64 { b - b * self.0 / 100 } }
impl Rule for Flat { fn apply(&self, b: u64) -> u64 { b.saturating_sub(self.0) } }

// A blanket impl lets plain closures act as rules too.
impl<F: Fn(u64) -> u64> Rule for F { fn apply(&self, b: u64) -> u64 { self(b) } }

fn total_static<R: Rule>(rule: &R, items: &[u64]) -> u64 {
    items.iter().map(|&p| rule.apply(p)).sum()
}

// 2. Trait object: open set, chosen at runtime, heterogeneous collections.
fn total_dyn(rules: &[Box<dyn Rule>], items: &[u64]) -> u64 {
    // stack the rules: each one sees the previous one's output
    items.iter().map(|&p| rules.iter().fold(p, |acc, r| r.apply(acc))).sum()
}

// 3. Closure / fn pointer: one method, no named type needed.
fn total_closure(rule: impl Fn(u64) -> u64, items: &[u64]) -> u64 {
    items.iter().map(|&p| rule(p)).sum()
}

// 4. Enum: closed set, data-only, exhaustively matched, Clone + Debug + PartialEq for free.
#[derive(Debug, Clone, PartialEq)]
enum Policy { Pct(u64), Flat(u64), Stack(Vec<Policy>) }
impl Policy {
    fn apply(&self, b: u64) -> u64 {
        match self {
            Policy::Pct(p) => b - b * p / 100,
            Policy::Flat(f) => b.saturating_sub(*f),
            Policy::Stack(v) => v.iter().fold(b, |acc, r| r.apply(acc)),
        }
    }
}

fn main() {
    let items = [100, 200, 50];
    println!("static : {}", total_static(&Pct(10), &items));
    println!("closure: {}", total_closure(|p| p / 2, &items));
    println!("as Rule: {}", total_static(&|p: u64| p + 1, &items));
    let dynamic: Vec<Box<dyn Rule>> = vec![Box::new(Pct(10)), Box::new(Flat(5))];
    println!("dyn    : {}", total_dyn(&dynamic, &items));
    let policy = Policy::Stack(vec![Policy::Pct(10), Policy::Flat(5)]);
    println!("enum   : {}  ({policy:?})", items.iter().map(|&p| policy.apply(p)).sum::<u64>());
}
```

Decisions worth noticing:

- The trait stays one method wide. Strategy is "one varying step"; if you need five methods you probably have an object, not a strategy.
- The blanket `impl<F: Fn(u64) -> u64> Rule for F` makes closures first-class without a second API. Without it, callers would need a wrapper type just to pass a closure to a function that takes `R: Rule`.
- The enum version holds only data, so the strategy can be printed, compared, cloned, stored in a config file and sent between threads with no extra bounds. That is usually what you want from a *configuration* value.

## Why this works in Rust

- **Monomorphization**: `total_static::<Pct>` is compiled as its own function with `Pct::apply` inlined into the loop. There is no indirect call to predict.
- **Vtables are an opt-in**: `Box<dyn Rule>` is a fat pointer (data pointer plus vtable pointer). You pay for one indirect call per `apply`, and the optimizer usually cannot inline through it.
- **Closures are anonymous structs** that implement `Fn`/`FnMut`/`FnOnce`. A closure that captures nothing is zero-sized and can coerce to a `fn` pointer.
- **Exhaustive `match`** turns "I added a strategy" into a compile error in every place that must handle it. A trait cannot give you that.
- **Coherence** is why the blanket closure impl is allowed: `Rule` is your trait, so you may implement it for any `F` that meets the bound. The cost is that you can no longer write `impl Rule for SomeFn` for conflicting types.

Measured on this machine (aarch64, `rustc -O`, 200 million calls, one run each, so read the ratios and not the digits):

```rust
use std::hint::black_box;
use std::time::Instant;

trait Price { fn price(&self, base: u64) -> u64; }
struct Pct(u64);
struct Flat(u64);
impl Price for Pct { fn price(&self, b: u64) -> u64 { b - b * self.0 / 100 } }
impl Price for Flat { fn price(&self, b: u64) -> u64 { b.saturating_sub(self.0) } }
enum Rule { Pct(u64), Flat(u64) }
impl Rule {
    fn price(&self, b: u64) -> u64 {
        match self { Rule::Pct(p) => b - b * p / 100, Rule::Flat(f) => b.saturating_sub(*f) }
    }
}
fn generic<P: Price>(p: &P, n: u64) -> u64 { (0..n).fold(0, |a, i| a ^ p.price(black_box(i))) }

fn main() {
    let n = 2_000_000; // raise to 200_000_000 and build with -O for real numbers
    let t = Instant::now();
    let a = generic(&Pct(10), n);
    println!("generic      {:?} {a}", t.elapsed());
    let v: Vec<Box<dyn Price>> = vec![Box::new(Pct(10)), Box::new(Flat(3))];
    let t = Instant::now();
    let mut a = 0;
    for i in 0..n { a ^= v[(i & 1) as usize].price(black_box(i)); }
    println!("dyn mixed    {:?} {a}", t.elapsed());
    let e = [Rule::Pct(10), Rule::Flat(3)];
    let t = Instant::now();
    let mut a = 0;
    for i in 0..n { a ^= e[(i & 1) as usize].price(black_box(i)); }
    println!("enum mixed   {:?} {a}", t.elapsed());
    println!("size_of: Pct={} &dyn={} Box<dyn>={} Rule={} Box<dyn Fn>={} fn ptr={}",
        size_of::<Pct>(), size_of::<&dyn Price>(), size_of::<Box<dyn Price>>(),
        size_of::<Rule>(), size_of::<Box<dyn Fn(u64) -> u64>>(), size_of::<fn(u64) -> u64>());
}
```

Results I got at 200 million calls on two runs: generic (single rule, inlined) 130 to 160 ms, `dyn` alternating two rules about 335 ms, `enum` alternating two rules 380 to 415 ms. (A `Box<dyn Fn>` variant, not shown, landed near the `dyn` number.) Sizes: `Pct` 8, `&dyn Price` 16, `Box<dyn Price>` 16, `Rule` 16, `Box<dyn Fn>` 16, `fn` pointer 8. Two honest conclusions: (1) static dispatch with inlining roughly halves the time here (it also skips the work of choosing a rule, so treat it as an upper bound on the gain), and (2) an enum is *not* automatically faster than a vtable; with an unpredictable alternating pattern both pay for a branch, and the enum's `match` can even lose. Choose the enum for its data-ness and exhaustiveness, not for speed folklore. (Project 31 has you repeat this on a real workload.)

## Variants and trade-offs

| Encoding | Set of strategies | Chosen at | Per-call cost | Heap | Extra capabilities |
|---|---|---|---|---|---|
| `fn f<S: Strategy>(s: &S)` | open (anyone implements the trait) | compile time | inlinable | none | monomorphized per type; code size grows |
| `&dyn Strategy` / `Box<dyn Strategy>` | open | runtime | one indirect call | box only if owned | heterogeneous `Vec`; needs dyn compatibility |
| `impl Fn(..)` / `Box<dyn Fn(..)>` | open | compile / run | inlinable / indirect | box only if dyn | captures state; no name, no `Debug`/`Eq` |
| `fn(..) -> ..` pointer | open | runtime | indirect, no capture | none | 8 bytes, `Copy`, `Eq`; no captured state |
| `enum Strategy { .. }` | closed (you own the list) | runtime | a branch | none | `Clone`, `Debug`, `PartialEq`, serializable, exhaustive |

Choosing:

- **Library users must add their own** (plugins, comparators): trait, closure or trait object. See `sort_by` below and [project 14](../projects/14-plugin-bus.md).
- **You own all the cases and want them in a config file or a test assertion**: enum.
- **Single method, called from one place**: closure. Do not invent a trait for it.
- **Mix of both**: an enum with an escape hatch variant, `Custom(Box<dyn Fn(u64) -> u64>)`. You lose `Clone`/`PartialEq` on that variant, so use it only if the escape hatch is truly needed.
- **When NOT to use Strategy at all**: if there is exactly one implementation and no test needs a second one, a plain function is the right answer. If the "strategies" differ in *state* more than in behaviour, you probably want a state machine ([10](10-state-machines-enum-vs-typestate.md)).

A retry policy shows the escape-hatch variant and why a closed enum shines when you need to print and compare it:

```rust
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Backoff {
    Fixed(Duration),
    Exponential { base: Duration, max: Duration },
}

impl Backoff {
    fn delay(&self, attempt: u32) -> Duration {
        match *self {
            Backoff::Fixed(d) => d,
            Backoff::Exponential { base, max } => {
                base.saturating_mul(1u32.checked_shl(attempt).unwrap_or(u32::MAX)).min(max)
            }
        }
    }
}

fn retry<T, E>(policy: Backoff, max: u32, mut op: impl FnMut(u32) -> Result<T, E>) -> Result<T, E> {
    let mut attempt = 0;
    loop {
        match op(attempt) {
            Ok(v) => return Ok(v),
            Err(e) if attempt + 1 >= max => return Err(e),
            Err(_) => {
                let d = policy.delay(attempt);
                println!("attempt {attempt} failed; sleeping {d:?} (no real sleep in demo)");
                attempt += 1;
            }
        }
    }
}

fn main() {
    let p = Backoff::Exponential { base: Duration::from_millis(100), max: Duration::from_secs(1) };
    assert_eq!(p, p.clone());
    let r: Result<u32, &str> = retry(p, 5, |n| if n < 3 { Err("flaky") } else { Ok(n) });
    println!("{r:?}");
    println!("{:?}", Backoff::Fixed(Duration::from_secs(2)).delay(7));
}
```

The policy is `Copy`, `Debug`, and comparable, so a test can assert `config.backoff == Backoff::Fixed(..)`. The operation, in contrast, is a closure (`FnMut`) because it is called from one place and needs to capture caller state.

## Seen in the standard library

```rust
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

fn main() {
    // Closure strategy: the ordering is a parameter of the algorithm.
    let mut words = vec!["pear", "fig", "banana"];
    words.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
    words.sort_by_key(|w| std::cmp::Reverse(w.len()));
    println!("{words:?}");

    // Closure strategy again: `max_by` over floats, since f64 is not Ord.
    let best = [1.5f64, 3.2, 2.0].into_iter().max_by(|a, b| a.total_cmp(b));
    println!("{best:?}");

    // Trait + generics strategy: the hashing algorithm is a type parameter `S: BuildHasher`.
    let mut m: HashMap<&str, i32, BuildHasherDefault<DefaultHasher>> = HashMap::default();
    m.insert("k", 1);
    println!("{} {:?}", m.len(), m.hasher().hash_one("k") == m.hasher().hash_one("k"));

    // Enum strategy: a closed set of behaviours chosen by value.
    let o = std::cmp::Ordering::Less;
    println!("{:?} {:?}", o.reverse(), 3.cmp(&4).then_with(|| 1.cmp(&0)));
}
```

`slice::sort_by` (closure), `HashMap<K, V, S>` with `S: BuildHasher` (trait + generics, with the default `RandomState`), and `std::cmp::Ordering` (closed enum) are three of the four encodings in one standard library.

## Apply it

1. In [project 07](../projects/07-graphlab.md), the shortest-path code takes a pluggable edge-weight function (and a heuristic, if you built A*). Write it first as `impl Fn(NodeId, NodeId) -> u64`, then as a trait with `fn cost(&self, a, b) -> u64`. *Self-check*: which version lets a caller pass a closure that captures a `HashMap` without any adapter type?
2. In [project 14](../projects/14-plugin-bus.md), the middleware chain stores `Vec<Box<dyn Middleware>>`. Add a closed `enum BuiltinMiddleware { Log, RateLimit(u32) }` plus a `Custom(Box<dyn Middleware>)` variant. *Self-check*: what do you lose on the `Custom` variant, and which derives now fail?
3. In [project 31](../projects/31-raytrace.md), you measure `dyn Hittable` against `enum Shape`. Add a third arm: a generic `Scene<H: Hittable>` holding a single concrete type. *Self-check*: what happens to the generic version's speed once the scene needs spheres and planes together, and why?
4. Replace a `bool` or integer "mode" flag in any earlier project with an enum strategy. *Self-check*: did the compiler point out any call site you had forgotten?

## Checklist

- Is the set of strategies open (users add their own) or closed (I own the list)? Does my encoding match?
- Is the choice made once at start-up (generics fit) or per request (enum or `dyn`)?
- Does the trait have exactly one varying method? If not, is it really Strategy?
- Could a closure replace this trait, and does the caller need a name, `Debug`, or `PartialEq` on it?
- Am I paying for a `Box<dyn ..>` where `&dyn` or a generic would do?
- Have I measured, or am I trusting "enums are faster than dyn"?
- If I use an enum, is there an escape hatch variant, and have I accepted what it costs?
