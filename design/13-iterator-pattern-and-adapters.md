# 13 — The Iterator pattern and adapters

In most languages the Iterator pattern is a design-patterns-book chapter. In Rust it is the core abstraction for "a sequence of things": `for` loops, `collect`, `sum`, `?`-aware `Result` collection and most of the standard library's collection API are built on one small trait. Read this after [project 08](../projects/08-mdlite.md) (a parser that is itself an iterator), [project 15](../projects/15-csvstream.md) (where `Iterator` turns out not to be enough) and [project 18](../projects/18-avlmap.md) (iterators that borrow into a tree).

## The problem

You own a data source: a stack of values, a stream of characters, a tree. Callers want to walk it, filter it, transform it, stop early, and sometimes mutate the elements, all without you exposing the representation and without allocating an intermediate `Vec` for every step.

```text
for x in my_collection { .. }        // by value
for x in &my_collection { .. }       // by shared reference
for x in &mut my_collection { .. }   // by mutable reference
my_collection.iter().filter(..).map(..).sum()   // composed, lazy
```

The decision is: which traits do I implement, which types do I name, and what do I return from helper functions?

## The tempting-but-wrong version

Three habits carry over from other languages. First, return a freshly built `Vec` from every step and loop with an index (every stage allocates, and `take(1)` still pays for the whole input). Second, mutate the collection while walking it, as one would with a Java `for-each` plus `list.add`. Rust refuses, because the iterator holds a shared borrow of the vector for the whole loop:

```rust,compile_fail E0502
fn main() {
    let mut v = vec![1, 2, 3];
    for x in &v {
        if *x == 2 {
            v.push(4); // error[E0502]: cannot borrow `v` as mutable
        }
    }
}
```

Third, try to write the classic "cursor returns a reference into my buffer" iterator, `Iterator<Item = &str>` over a reused buffer. The associated type has nowhere to get a lifetime from (current rustc rejects it with a plain error, no code, and suggests a separate borrowing type):

```rust,compile_fail
struct Lines {
    buf: String,
}

impl Iterator for Lines {
    type Item = &str; // error: `Item` is declared without lifetime parameters
    fn next(&mut self) -> Option<&str> {
        None
    }
}

fn main() {}
```

What is wrong, beyond the errors: eager `Vec`s destroy laziness and early exit; index loops invite bounds checks and off-by-one bugs; and a design that exposes `get(i)` and `len()` instead of an iterator forces every caller to know your layout.

## The idiomatic Rust version

Implement `Iterator` for a small state struct. One required method, `next`; everything else (`map`, `filter`, `sum`, `zip`, ...) is provided. Add `size_hint` when you know it, plus the marker traits that are true.

```rust
use std::iter::FusedIterator;

struct Countdown(u32);

impl Iterator for Countdown {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        let n = self.0.checked_sub(1)?;
        self.0 = n;
        Some(n + 1)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.0 as usize;
        (n, Some(n))
    }
}
impl ExactSizeIterator for Countdown {}
impl FusedIterator for Countdown {}

fn main() {
    let c = Countdown(5);
    println!("len = {}", c.len());
    let s: u32 = c.filter(|n| n % 2 == 1).map(|n| n * 10).sum();
    println!("{s}");
}
```

For a collection, implement `IntoIterator` three times so that all three `for` forms work. Name the iterator types by reusing the ones from the backing store, so you write no new `Iterator` impl at all:

```rust
struct Stack<T> { items: Vec<T> }

impl<T> Stack<T> {
    fn iter(&self) -> std::slice::Iter<'_, T> { self.items.iter() }
    fn iter_mut(&mut self) -> std::slice::IterMut<'_, T> { self.items.iter_mut() }
}

impl<T> IntoIterator for Stack<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter { self.items.into_iter() }
}
impl<'a, T> IntoIterator for &'a Stack<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}
impl<'a, T> IntoIterator for &'a mut Stack<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter { self.iter_mut() }
}

fn main() {
    let mut s = Stack { items: vec![1, 2, 3, 4] };
    for x in &mut s { *x *= 10; }
    for x in &s { print!("{x} "); }
    println!();
    let total: i32 = s.into_iter().sum();
    println!("{total}");
}
```

When the standard adapters are not enough, write an adapter struct (`struct Pairwise<I: Iterator> { iter: I, prev: Option<I::Item> }` with its own `Iterator` impl) and expose it through an extension trait with a blanket impl, `trait IterExt: Iterator + Sized { fn pairwise(self) -> Pairwise<Self> }` and `impl<I: Iterator> IterExt for I {}`, so it chains like the built-ins.

`Peekable` is the adapter for one-token lookahead. Store it in a struct and your parser is itself an iterator, which is the shape of [project 08](../projects/08-mdlite.md)'s event stream:

```rust
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug, PartialEq)]
enum Tok { Num(u64), Plus, Star }

struct Lexer<'a> { chars: Peekable<Chars<'a>> }

impl Iterator for Lexer<'_> {
    type Item = Result<Tok, String>;
    fn next(&mut self) -> Option<Self::Item> {
        while self.chars.next_if(|c| c.is_whitespace()).is_some() {}
        let c = *self.chars.peek()?;
        if let Some(d) = c.to_digit(10) {
            self.chars.next();
            let mut n = u64::from(d);
            while let Some(d) = self.chars.next_if(char::is_ascii_digit).and_then(|c| c.to_digit(10)) {
                n = n * 10 + u64::from(d);
            }
            return Some(Ok(Tok::Num(n)));
        }
        self.chars.next();
        Some(match c {
            '+' => Ok(Tok::Plus),
            '*' => Ok(Tok::Star),
            other => Err(format!("unexpected {other:?}")),
        })
    }
}

fn main() {
    let toks: Result<Vec<Tok>, String> = Lexer { chars: "12 + 3*45".chars().peekable() }.collect();
    println!("{toks:?}");
    let bad: Result<Vec<Tok>, String> = Lexer { chars: "1 - 2".chars().peekable() }.collect();
    println!("{bad:?}");
}
```

Note that `collect::<Result<Vec<_>, _>>()` stops at the first `Err` and never pulls the rest of the input.

Finally, helpers return `impl Iterator` instead of a concrete adapter chain or a `Vec`. In edition 2024 the returned type automatically captures every lifetime and generic in scope:

```rust
fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split_whitespace().filter(|w| w.len() > 2)
}

fn evens(v: &[u32]) -> impl Iterator<Item = u32> {
    // Captures the lifetime of `v` without writing `+ '_` (new in edition 2024).
    v.iter().copied().filter(|n| n % 2 == 0)
}

fn main() {
    println!("{:?}", words("a quick brown fox").collect::<Vec<_>>());
    println!("{}", evens(&[1, 2, 3, 4]).sum::<u32>());
}
```

## Why this works in Rust

- **Laziness and fusion**: an adapter chain is a nested struct, such as `Filter<Map<Countdown, F>, G>`. Nothing runs until a consumer calls `next`, and the whole stack monomorphizes into one loop with no intermediate allocation.
- **One trait, three ownership modes**: `for x in v` is sugar for `IntoIterator::into_iter(v)`. Implementing it for `T`, `&T` and `&mut T` gives by-value, shared and exclusive iteration, and the borrow checker ties the iterator's lifetime to the borrow, which is exactly why `E0502` above is the correct answer.
- **`Item` is chosen per iterator**: `Vec<T>` yields `T`, `&Vec<T>` yields `&T`, `&mut Vec<T>` yields `&mut T`. The same collection, three different `Item` types, no new concepts.
- **`&mut` items are sound**: a `slice::IterMut` hands out disjoint `&mut T`, one per element, and never revisits an element. The borrow checker cannot see that disjointness; the standard library proves it once with `unsafe`, and you reuse the proof by delegating (as `Stack::iter_mut` does) or by `split_first_mut` recursion in safe code.
- **Marker traits are promises**: `ExactSizeIterator` makes `len()` trustworthy, `FusedIterator` promises `None` stays `None`, `DoubleEndedIterator` unlocks `rev()`. Adapters forward them only when the inner iterator has them.

### Where Iterator stops: lending iterators

`Iterator::next(&mut self) -> Option<Self::Item>` has no relationship between the `&mut self` borrow and `Item`. So an item can never borrow from the iterator itself, and "yield overlapping mutable windows" or "yield a record that points into my reused buffer" cannot be an `Iterator`. The standard library has `windows` and `chunks_mut`, but no `windows_mut` (calling it is `E0599`).

The fix is a trait whose item has a lifetime tied to each `next` call (a generic associated type), driven by `while let`. It works, but you give up `for`, `map`, `filter`, `collect`:

```rust
trait Lending {
    type Item<'a> where Self: 'a;
    fn next(&mut self) -> Option<Self::Item<'_>>;
}

struct WindowsMut<'s, T> { slice: &'s mut [T], pos: usize, size: usize }

impl<'s, T> Lending for WindowsMut<'s, T> {
    type Item<'a> = &'a mut [T] where Self: 'a;
    fn next(&mut self) -> Option<&mut [T]> {
        let w = self.slice.get_mut(self.pos..self.pos + self.size)?;
        self.pos += 1;
        Some(w)
    }
}

fn main() {
    let mut data = [1, 2, 3, 4];
    let mut it = WindowsMut { slice: &mut data, pos: 0, size: 2 };
    while let Some(w) = it.next() {
        w[1] += w[0]; // running sum
    }
    println!("{data:?}");
}
```

The price is the point of the trait: each item must be dead before the next `next` call, so holding `let a = it.next(); let b = it.next();` and using `a` afterwards is `E0499`. That is why [project 15](../projects/15-csvstream.md) ends with `fn next_record(&mut self) -> Option<Record<'_>>` as an inherent method and not as an `Iterator` impl.

### Internal versus external iteration

`next` is *external* iteration: the caller drives. `fold`, `try_fold`, `for_each` and `sum` are *internal*: the iterator drives, which lets it use its own loops (a chained or nested source can run two plain loops instead of re-checking state on every `next`). All consumers have default bodies written in terms of `next`, and overriding `fold` is how an iterator opts in. Here a counter proves which path `sum` takes:

```rust
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static FOLDS: AtomicUsize = AtomicUsize::new(0);
static NEXTS: AtomicUsize = AtomicUsize::new(0);

struct Evens(std::ops::Range<u32>);

impl Iterator for Evens {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        NEXTS.fetch_add(1, Relaxed);
        self.0.by_ref().find(|n| n % 2 == 0)
    }
    fn fold<B, F: FnMut(B, u32) -> B>(self, init: B, mut f: F) -> B {
        FOLDS.fetch_add(1, Relaxed);
        self.0.fold(init, |acc, n| if n % 2 == 0 { f(acc, n) } else { acc })
    }
}

fn main() {
    let total: u32 = Evens(0..10).sum();
    println!("sum={total} folds={} nexts={}", FOLDS.load(Relaxed), NEXTS.load(Relaxed));
    // try_fold stops early, and the iterator stays usable afterwards.
    let mut it = 1u32..;
    let r = it.try_fold(0u32, |a, x| if a + x > 10 { ControlFlow::Break(a) } else { ControlFlow::Continue(a + x) });
    println!("{r:?} next={:?}", it.next());
}
```

Rule of thumb: write `next`; override `fold` only when you have a measured reason (nested or chained sources); consume with the highest-level method that fits.

### Returning iterators and the edition 2024 capture rules

Before edition 2024, `-> impl Iterator` captured only type parameters, so borrowing from an argument needed `+ '_`. In 2024 it captures *everything* in scope. That is the right default for `evens(v: &[u32])` above, but occasionally you return an iterator that does not borrow at all, and over-capture keeps the argument borrowed:

```rust,compile_fail E0502
fn indices(v: &[String]) -> impl Iterator<Item = usize> {
    0..v.len() // holds no reference, but the return type captures `v`'s lifetime
}

fn main() {
    let mut v = vec!["a".to_string()];
    let it = indices(&v);
    v.push("b".to_string()); // error[E0502]: cannot borrow `v` as mutable
    println!("{}", it.count());
}
```

Opt out with the precise-capturing syntax `use<>`, which lists exactly which generics the type captures (here none):

```rust
fn indices(v: &[String]) -> impl Iterator<Item = usize> + use<> {
    0..v.len()
}

fn main() {
    let mut v = vec!["a".to_string()];
    let it = indices(&v);
    v.push("b".to_string());
    println!("{}", it.count());
}
```

An `impl Iterator` is one concrete type, so two `if`/`else` branches returning different adapter chains fail with `E0308`. The fix is a trait object, `Box<dyn Iterator<Item = u32> + '_>`, with one allocation and one indirect call per `next`, or an enum implementing `Iterator` if the set of shapes is closed (see Variants).

## Variants and trade-offs

| Need | Tool | Cost / limit |
|---|---|---|
| Walk a data source you own | implement `Iterator` on a state struct | one method; add `size_hint` |
| `for` over `T`, `&T`, `&mut T` | three `IntoIterator` impls | name `IntoIter` by delegating to the backing store |
| One-off sequence from a closure | `std::iter::from_fn`, `successors` | no named type, so cannot be stored in a struct field without `impl`/`Box` |
| New chainable operation | adapter struct + extension trait | more code than a closure chain; worth it if reused |
| Return a chain from a function | `-> impl Iterator<Item = T>` | one concrete type; 2024 captures all lifetimes (`use<..>` to narrow) |
| Return one of several chains | `Box<dyn Iterator + '_>` or a hand-written enum | allocation and indirect `next` / boilerplate |
| Item borrows from the iterator | lending trait (GAT) or an inherent `next_record` | no `for`, no adapters; items must not overlap |
| Lookahead | `Peekable` (one item) | `peek` takes `&mut self`; for more, buffer in your own struct |
| Many results, first error wins | `collect::<Result<C, E>>()` | stops at first `Err`; also works for `Option` |
| Backwards or two-ended | `DoubleEndedIterator` | extra method to implement; `rev()`, `rposition` come free |

When *not* to build an iterator: if callers always need the whole result (a sorted vector, a summary), return it; if the "sequence" is really a push-style stream with side effects, a callback or a channel ([12](12-observer-events-and-channels.md)) is clearer. For a user-visible wrapper around a chain, prefer a named `struct Iter<'a>` over `impl Iterator` in public library APIs when you need to add trait impls (`ExactSizeIterator`, `Clone`) later without a breaking change.

## Seen in the standard library

```rust
use std::any::type_name_of_val;

fn main() {
    let v = vec![1, 2, 3, 4];

    // The three IntoIterator impls on Vec: three Item types.
    let a = IntoIterator::into_iter(&v);
    println!("{}", type_name_of_val(&a));
    let b = v.clone().into_iter();
    println!("{}", type_name_of_val(&b));

    // Adapters are plain structs, and size_hint flows through them.
    let chain = v.iter().map(|x| x * 2).filter(|x| *x > 2);
    println!("{:?} {:?}", chain.size_hint(), v.iter().rev().size_hint());

    // Peekable wraps any iterator, FromIterator drives collect, Result and Option collect.
    let mut p = v.iter().peekable();
    println!("{:?}", p.peek());
    println!("{:?}", p.next_if_eq(&&1));
    let parsed: Result<Vec<i32>, _> = "1 2 x".split(' ').map(str::parse::<i32>).collect();
    println!("{}", parsed.is_err());

    // chunks_mut yields disjoint windows, where windows_mut cannot exist as an Iterator.
    let mut arr = [0u8; 6];
    for (i, c) in arr.chunks_mut(2).enumerate() {
        c.fill(i as u8);
    }
    println!("{arr:?}");
}
```

`Vec<T>`/`&Vec<T>`/`&mut Vec<T>` (three `IntoIterator` impls), `std::iter::Peekable`, `Map`/`Filter`/`Rev` (adapter structs), `FromIterator` for `Vec`, `String`, `HashMap`, `Result` and `Option`, `slice::chunks_mut` (the safe, non-overlapping cousin of the lending case), and `Chain` (which overrides `fold`) all follow this chapter's shape.

## Apply it

1. In [project 08](../projects/08-mdlite.md), the parser yields `Event<'a>` values that borrow the source. Make the rendering entry point return `impl Iterator<Item = Event<'_>>` instead of a `Vec<Event>`. *Self-check*: with edition 2024's capture rules, what does the returned type borrow, and what would `+ use<>` mean there?
2. In [project 15](../projects/15-csvstream.md), implement `next_record` as an inherent method, then try writing `impl Iterator for Reader` with `Item = Record<'_>` and read the error. *Self-check*: which of `for`, `map`, `collect` still work on your lending reader, and why do the others not?
3. In [project 18](../projects/18-avlmap.md), give `AvlMap` the three `IntoIterator` impls, with an in-order `Iter` that keeps a stack of node references. *Self-check*: why does `IterMut` need the borrow of each node's value to be split from the borrow of its children?
4. In [project 13](../projects/13-lexkit.md), make the lexer an `Iterator<Item = Result<Token, LexError>>` and test `collect::<Result<Vec<_>, _>>()`. *Self-check*: after the first error, how many more characters does `collect` read?

## Checklist

- Is this a sequence the caller should be able to stop early and compose lazily, or does it really need to be a `Vec`?
- Did I implement `IntoIterator` for `T`, `&T` and `&mut T`, and could I delegate the iterator types to the backing store?
- Did I add `size_hint` and the true marker traits (`ExactSizeIterator`, `FusedIterator`, `DoubleEndedIterator`)?
- Is a closure chain or `iter::from_fn` enough, or is this adapter reused enough to deserve a struct plus extension trait?
- Does my parser need lookahead, and is `Peekable` (one item) sufficient?
- Does any item need to borrow from the iterator itself? If so, I need a lending API and have given up `for` and adapters.
- Does my `-> impl Iterator` capture more than it needs in edition 2024, and do I need `use<..>`?
- Do all branches return the same concrete iterator type, or do I need `Box<dyn Iterator>` or an enum?
