# 23 — Choosing abstractions: a decision guide

Rust gives you several tools for nearly every design problem: generics, trait objects, enums and closures for polymorphism; owned or borrowed data; `Rc`, `Arc` or an index for sharing; threads or async; `Result` or panic; functions or macros. This guide gives the default for each choice, the reason, and the condition under which to deviate. Use it as a lookup when a design decision stalls, after you have built a few projects; every rule points to the design document or project that practices it.

## The problem

Experienced programmers from other languages tend to pick one abstraction and use it for everything: an interface for every behavior, a shared pointer for every relation, an exception for every failure. In Rust each of these choices changes the type signature, the performance, and what the compiler can prove. Choosing late and by habit gives code that fights the borrow checker or pays costs it did not need to.

## The tempting-but-wrong version

Using one tool everywhere. Here a closure-sized decision becomes a trait object hierarchy, and the caller still cannot pass a plain function with captured state without boxing:

```rust
trait Predicate { fn test(&self, x: i32) -> bool; }
struct IsEven;
struct GreaterThan(i32);
impl Predicate for IsEven { fn test(&self, x: i32) -> bool { x % 2 == 0 } }
impl Predicate for GreaterThan { fn test(&self, x: i32) -> bool { x > self.0 } }

fn count(items: &[i32], p: &dyn Predicate) -> usize { items.iter().filter(|&&x| p.test(x)).count() }

fn main() {
    let p: Box<dyn Predicate> = Box::new(GreaterThan(2));
    println!("{}", count(&[1, 2, 3, 4], &*p));
    let _ = IsEven;
}
```

It works, but it has an allocation, a vtable call per element, a new type per tiny idea, and an API that takes a trait object, so nobody can call it with a closure. The sections below show the better default for each choice.

## The idiomatic Rust version

### 1. Generics vs trait objects vs enums vs closures

| Situation | Choose | Reason |
|---|---|---|
| One small piece of behavior passed in | closure, `impl Fn` | no type to declare, inlined |
| Many behaviors, known at compile time, hot path | generic `T: Trait` | monomorphized, inlinable |
| A fixed, closed set of alternatives | `enum` | exhaustive `match`, no allocation |
| Open set, chosen at runtime, plugins | `Box<dyn Trait>` | one compiled function for all types |
| Heterogeneous collection of an open set | `Vec<Box<dyn Trait>>` | the only way to store different types together |
| Callback stored in a struct | `Box<dyn Fn>` or a generic field | `dyn` when many different callbacks share one field type |

One predicate, four representations, and the real sizes:

```rust
use std::mem::size_of;

trait Pred { fn test(&self, x: i32) -> bool; }
struct Gt(i32);
impl Pred for Gt { fn test(&self, x: i32) -> bool { x > self.0 } }

enum PredE { Even, Gt(i32) }
impl PredE {
    fn test(&self, x: i32) -> bool { match self { PredE::Even => x % 2 == 0, PredE::Gt(n) => x > *n } }
}

fn count_closure(v: &[i32], f: impl Fn(i32) -> bool) -> usize { v.iter().filter(|&&x| f(x)).count() }
fn count_generic<P: Pred>(v: &[i32], p: &P) -> usize { v.iter().filter(|&&x| p.test(x)).count() }
fn count_dyn(v: &[i32], p: &dyn Pred) -> usize { v.iter().filter(|&&x| p.test(x)).count() }
fn count_enum(v: &[i32], p: &PredE) -> usize { v.iter().filter(|&&x| p.test(x)).count() }

fn main() {
    let v = [1, 2, 3, 4, 5];
    let n = 2;
    assert_eq!(count_closure(&v, |x| x > n), 3);   // closure captures `n`
    assert_eq!(count_generic(&v, &Gt(2)), 3);      // static dispatch
    assert_eq!(count_dyn(&v, &Gt(2)), 3);          // vtable call, no Box needed for a borrow
    assert_eq!(count_enum(&v, &PredE::Gt(2)), 3);  // match
    println!("Gt={} PredE={} &dyn Pred={} Box<dyn Pred>={}",
        size_of::<Gt>(), size_of::<PredE>(), size_of::<&dyn Pred>(), size_of::<Box<dyn Pred>>());
}
```

Prints `Gt=4 PredE=8 &dyn Pred=16 Box<dyn Pred>=16`: the trait object is a two-word fat pointer (data plus vtable), the enum carries a tag. Note `count_dyn` takes a plain `&dyn Pred`, with no `Box`. Practice: [design 09](09-strategy-trait-closure-or-enum.md), [design 15](15-decorator-middleware-and-adapter.md), [project 14](../projects/14-plugin-bus.md).

### 2. Owned vs borrowed

| Position | Default | Deviate when |
|---|---|---|
| Parameter you only read | `&str`, `&[T]`, `&T` | you need to store it: take `String`/`Vec`/`impl Into<String>` |
| Parameter you consume or store | owned value (`String`, `Vec<T>`) | callers usually have a borrow and the clone would be hidden: take owned anyway and let them choose |
| Return value | owned | it is a view into `&self`: return `&str` or `&[T]` |
| Struct field | owned | zero-copy parsing in a hot path: borrow with a lifetime |
| Cheaply cloneable shared data | `Arc<T>` / `Rc<T>` | see section 3 |

```rust
struct User { name: String }

impl User {
    fn new(name: impl Into<String>) -> User { User { name: name.into() } } // stores: takes ownership
    fn name(&self) -> &str { &self.name }                                  // views: borrows
}

fn shout(s: &str) -> String { s.to_uppercase() }                           // reads: borrows

fn main() {
    let owned = String::from("ann");
    let u1 = User::new("bob");     // &str literal converts once
    let u2 = User::new(owned);     // String moves in, no copy
    println!("{} {} {}", shout(u1.name()), shout(u2.name()), shout("x"));
}
```

Practice: [design 02](02-api-ergonomics-and-ownership.md), [design 01](01-newtype-and-parse-dont-validate.md) and the catalogue entries in [design 22](22-rust-anti-patterns-catalogue.md).

### 3. `Rc` vs `Arc` vs an index

| Need | Choose | Notes |
|---|---|---|
| Single owner, others only look | plain ownership and `&` | try this first |
| Many references to a graph or tree that you build once | `Vec<Node>` + index | `Copy` handles, no runtime checks ([design 20](20-data-oriented-design-and-ecs.md)) |
| Shared ownership on one thread | `Rc<T>` (+ `RefCell` if mutated) | non-atomic count; not `Send` |
| Shared across threads | `Arc<T>` (+ `Mutex`/`RwLock`) | atomic count; pay only when needed |
| Shared and long-lived but identity by name | interned id ([design 08](08-interning-flyweight-and-handles.md)) | |
| Back-pointers | `Weak<T>` or an index | avoids leaks from cycles |

The compiler enforces the thread choice:

```rust,compile_fail,E0277
use std::rc::Rc;
use std::thread;

fn main() {
    let shared = Rc::new(5);
    let h = thread::spawn(move || println!("{shared}")); // `Rc<i32>` cannot be sent between threads
    h.join().unwrap();
}
```

Swap `Rc` for `Arc` and it compiles; start with `Rc` in single-threaded code and let the error tell you when you cross a thread. Practice: [design 19](19-concurrency-patterns.md), [project 19](../projects/19-chatd.md), [project 23](../projects/23-slabby.md).

### 4. Sync vs async

| Workload | Choose | Reason |
|---|---|---|
| CPU-bound, data-parallel | threads, `thread::scope` | async gives nothing |
| A few dozen blocking connections | threads + channels | simplest, easy to reason about |
| Thousands of mostly-idle connections or timers | async | task state is small, threads are not |
| Library used by both worlds | sync core + thin async shell | tests need no executor ([design 21](21-async-design-patterns.md)) |
| Mixing blocking calls into async | hand off to a thread | a blocked executor thread stalls all tasks on it |

```rust
use std::thread;

// Decision code is sync; either world can call it.
fn parse_kv(line: &str) -> Option<(&str, &str)> { line.split_once('=') }

fn main() {
    let lines = ["a=1", "b=2", "junk"];
    // threaded world: scoped threads borrow `lines`
    let n: usize = thread::scope(|s| {
        let h = s.spawn(|| lines.iter().filter_map(|l| parse_kv(l)).count());
        h.join().unwrap()
    });
    assert_eq!(n, 2);
    // an async shell would call the same `parse_kv` after each `.await`
}
```

### 5. `Result` vs panic

| Failure kind | Choose | Reason |
|---|---|---|
| Bad input, I/O, missing file, anything a caller can handle | `Result<T, E>` | the caller decides |
| Violated invariant inside your own code (a bug) | `panic!`, `assert!`, `expect` | fail fast; continuing is worse |
| "Cannot happen" proven by earlier code | `expect("why")` | documents the proof |
| Absence is normal | `Option<T>` | not an error |
| Library boundary | typed error enum | callers can match ([design 03](03-error-design-layers.md)) |
| Application top level | one boxed or context error | `main` returns `Result<(), Box<dyn Error>>` |

```rust
use std::fmt;

#[derive(Debug)]
enum DivError { ByZero }
impl fmt::Display for DivError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "division by zero") }
}
impl std::error::Error for DivError {}

fn div(a: i32, b: i32) -> Result<i32, DivError> {      // caller-supplied data: Result
    if b == 0 { Err(DivError::ByZero) } else { Ok(a / b) }
}

fn middle(v: &[i32]) -> i32 {
    assert!(!v.is_empty(), "middle() requires a non-empty slice"); // caller contract: panic
    v[v.len() / 2]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", div(10, 2)?);
    println!("{}", middle(&[1, 2, 3]));
    assert!(div(1, 0).is_err());
    Ok(())
}
```

Two kinds of "wrong" need two tools: a bad *value* from outside is an expected event (`Result`), a bad *call* from inside is a bug (panic). Rust has no exceptions for the former because `?` keeps the error path visible in signatures.

### 6. Macro vs function

| Need | Choose | Reason |
|---|---|---|
| Anything a function can do | function (generic if needed) | type-checked, debuggable, documented |
| Variable number of arguments | `macro_rules!` | functions have fixed arity |
| Capture source text or location (`stringify!`, `line!`) | macro | only macros see tokens |
| Generate repetitive impls/types for many types | `macro_rules!` | no other abstraction produces items |
| Custom syntax (DSL) | macro | keep it small and well-tested |
| Reduce a three-line repetition | neither: a local closure or helper | do not pay macro costs |

```rust
// A function cannot take "any number of args, and print the expression text".
macro_rules! check {
    ($($cond:expr),+ $(,)?) => {
        $( if !$cond { println!("FAILED: {}", stringify!($cond)); } else { println!("ok: {}", stringify!($cond)); } )+
    };
}

// Generating impls for several types: a job for a macro.
trait Zero { fn zero() -> Self; }
macro_rules! impl_zero { ($($t:ty),*) => { $( impl Zero for $t { fn zero() -> Self { 0 as $t } } )* }; }
impl_zero!(i32, u64, f64);

fn add_all<T: Zero + std::ops::Add<Output = T> + Copy>(v: &[T]) -> T { v.iter().fold(T::zero(), |a, &b| a + b) }

fn main() {
    check!(add_all(&[1i32, 2]) == 3, add_all(&[1.5, 2.5]) == 4.0);
    assert_eq!(add_all(&[1u64, 2, 3]), 6);
}
```

Macros are the last resort because errors point into expansions and tools understand them less. Practice: [project 25](../projects/25-macrolab.md).

## Why this works in Rust

- **Monomorphization makes generics and closures free at runtime** and `dyn` explicit: the choice of cost is visible in the signature (`impl`/`T:` vs `dyn`).
- **Enums are sum types with exhaustive matching**, so "closed set" has a first-class representation that traits cannot offer.
- **Ownership and borrowing are part of the type,** so `String` vs `&str` communicates "stores" vs "reads" and the compiler checks it.
- **`Send`/`Sync` are auto traits,** which is why `Rc` vs `Arc` is enforced rather than a convention.
- **`Result` is an ordinary enum with `?` sugar,** so error handling composes with every other abstraction.
- **Macros operate on tokens before type checking,** which is both their power (arity, syntax) and their cost (poor errors).

## Variants and trade-offs

The tables above are the trade-offs. One more combined view for the most common question, "how do I make this extensible?":

| Extension need | Tool | Adding a new case costs |
|---|---|---|
| New operation over a fixed set of types | `enum` + `match` | one new function; none for the types |
| New type in an open set | trait + `dyn` | one new `impl`; none for callers |
| New behavior supplied by the caller | closure | nothing |
| New capability on a foreign type | extension trait | one trait and impl |
| Controlled, closed extension of your own trait | sealed trait | only your crate may add impls |

**When NOT to use this guide:** do not decide in advance for code that is small and may be thrown away. Write the concrete version, and when a second use appears, abstract. Rust makes refactoring safe enough that deferring the abstraction is cheap.

## Seen in the standard library

| Choice | Example in std |
|---|---|
| Closure | `Iterator::map`, `Option::map_or_else`, `thread::spawn` |
| Generic | `Vec<T>`, `HashMap<K, V, S>`, `impl AsRef<Path>` parameters |
| Trait object | `Box<dyn Error>`, `&mut dyn Write`, `Box<dyn Fn>` |
| Enum | `Option`, `Result`, `Ordering`, `Cow` |
| Borrowed vs owned | `str`/`String`, `[T]`/`Vec<T>`, `Path`/`PathBuf` |
| Rc vs Arc | `Rc` for single-thread, `Arc` for `thread::spawn` |
| Result vs panic | `File::open` returns `Result`; indexing `v[10]` panics |
| Macro | `vec!`, `format!`, `matches!`, `assert_eq!` |

```rust
use std::borrow::Cow;
use std::io::Write;

fn clean(s: &str) -> Cow<'_, str> { // borrowed when no change needed, owned otherwise
    if s.contains(' ') { Cow::Owned(s.replace(' ', "_")) } else { Cow::Borrowed(s) }
}

fn main() {
    let out: &mut dyn Write = &mut std::io::stdout(); // trait object: any writer
    writeln!(out, "{} {}", clean("a b"), clean("ab")).unwrap();
    assert!(matches!(clean("ab"), Cow::Borrowed(_)));
}
```

All other documents in this folder: [01 newtype](01-newtype-and-parse-dont-validate.md), [02 API ergonomics](02-api-ergonomics-and-ownership.md), [03 errors](03-error-design-layers.md), [05 builder](05-builder-and-typestate-builder.md), [06 RAII](06-raii-guards-and-scope-cleanup.md), [07 factories](07-factories-registries-and-dependency-injection.md), [08 interning](08-interning-flyweight-and-handles.md), [09 strategy](09-strategy-trait-closure-or-enum.md), [10 state machines](10-state-machines-enum-vs-typestate.md), [11 command](11-command-undo-and-history.md), [12 observer](12-observer-events-and-channels.md), [14 visitor](14-visitor-vs-enum-match-and-expression-problem.md), [15 decorator](15-decorator-middleware-and-adapter.md), [19 concurrency](19-concurrency-patterns.md), [20 data-oriented](20-data-oriented-design-and-ecs.md), [21 async](21-async-design-patterns.md), [22 anti-patterns](22-rust-anti-patterns-catalogue.md). Documents numbered 04, 13 and 16-18 are written by other batches; see the folder index.

## Apply it

1. **Audit a project.** Pick any finished project and list each `dyn`, each `Rc`/`Arc`, each `unwrap` and each macro. Justify each with one row of the tables above; replace one. Self-check: which replacement removed an allocation or a runtime check?
2. **Strategy three ways** ([project 14](../projects/14-plugin-bus.md), [design 09](09-strategy-trait-closure-or-enum.md)). Implement one subscriber filter as a closure, as an enum and as a `dyn Trait`, and benchmark them. Self-check: which fits "plugins loaded at runtime", and which fits "five built-in filters"?
3. **Sharing choice** ([project 19](../projects/19-chatd.md), [project 23](../projects/23-slabby.md)). For the room table, write down whether an index, `Arc<Mutex<_>>` or an owner thread fits, and why. Self-check: what changes if rooms can be deleted while clients hold a handle?
4. **Sync core** ([project 22](../projects/22-asynclib.md), [design 21](21-async-design-patterns.md)). Move one decision from an async function into a sync function and test it without an executor. Self-check: what did the async function keep?

## Checklist

- Is this polymorphism a closure, a generic, an enum or a trait object, and could the next cheaper one do?
- Does each function signature say whether it stores or only reads its arguments?
- Is every shared pointer needed, or would an index or plain ownership do?
- Does the code use threads or async for a reason that I can name?
- Are bad inputs returned as `Result` and violated contracts reported with panics?
- Could this macro be a function?
- Have I read the specific design document for the pattern in play ([19](19-concurrency-patterns.md), [20](20-data-oriented-design-and-ecs.md), [21](21-async-design-patterns.md), [22](22-rust-anti-patterns-catalogue.md))?
