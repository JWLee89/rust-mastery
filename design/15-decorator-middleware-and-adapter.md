# 15 — Decorator, middleware and adapter

Cross-cutting behaviour (logging, retries, caching, rate limiting, metrics) and glue between mismatched interfaces (a foreign type that lacks your trait, `io::Write` versus `fmt::Write`) are classic jobs for the Decorator and Adapter patterns. Rust does both without inheritance: a decorator is a generic struct that wraps another value implementing the same trait, and an adapter is a newtype plus `From`/trait impls. Read this after [project 14 (plugin-bus)](../projects/14-plugin-bus.md) has made you build a middleware chain, and revisit it with [project 19 (chatd)](../projects/19-chatd.md) and [project 29 (lsmlite)](../projects/29-lsmlite.md).

## The problem

Three handlers each need logging and timing. The tempting move is to paste the same prologue and epilogue into every one of them, and then again for retry, and then again for metrics. Now a fourth concern means editing every handler, and the order of concerns (log outside retry, or inside?) is baked into the text.

```rust
use std::time::Instant;

fn upper(req: &str) -> Result<String, String> {
    if req.is_empty() { Err("empty".into()) } else { Ok(req.to_uppercase()) }
}

// Cross-cutting code pasted around the business logic. Copy it per handler...
fn upper_logged(req: &str) -> Result<String, String> {
    let t = Instant::now();
    println!("-> {req}");
    let r = upper(req);
    println!("<- {r:?} ({} us)", t.elapsed().as_micros()); // ...and so on
    r
}

fn main() { let _ = upper_logged("hi"); }
```

## The tempting-but-wrong version

From Java, you write `Logged` as a wrapper class around "any `Handler`", and then try to wrap whatever you have at runtime, a `Box<dyn Handler>`:

```rust,compile_fail
// error[E0277]: the trait bound `Box<dyn Handler>: Handler` is not satisfied
trait Handler { fn call(&mut self, req: &str) -> Result<String, String>; }

struct Logged<H: Handler> { inner: H }
impl<H: Handler> Handler for Logged<H> {
    fn call(&mut self, req: &str) -> Result<String, String> {
        println!("-> {req}");
        self.inner.call(req)
    }
}

struct Upper;
impl Handler for Upper {
    fn call(&mut self, req: &str) -> Result<String, String> { Ok(req.to_uppercase()) }
}

fn main() {
    let boxed: Box<dyn Handler> = Box::new(Upper);
    let mut svc = Logged { inner: boxed }; // Box<dyn Handler> is not itself a Handler
    let _ = svc.call("x");
}
```

A `Box<dyn Trait>` does not implement `Trait` automatically (the trait's methods are in the vtable, but `Box<T>` is a different type that must opt in). The usual panicked reaction is to make everything `Box<dyn Handler>`, including fields (`inner: Box<dyn Handler>`), which means one allocation and one indirect call per layer, forever, even when the stack is fixed at compile time. The other tempting wrong move, for adapters, is trying to make a foreign type "be" your trait by implementing it directly:

```rust,compile_fail
// error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
use std::fmt;
impl fmt::Display for Vec<u8> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "bytes") }
}
fn main() {}
```

Both `Display` and `Vec` are foreign: the *orphan rule* forbids it, because two crates could otherwise give conflicting impls. There is no monkey-patching in Rust; you wrap instead.

## The idiomatic Rust version

Make a decorator a **generic struct over the thing it wraps**, implementing the same trait. The compiler builds the stack as one concrete nested type: no allocation, direct calls that can inline. A one-line newtype turns closures into services, and an extension trait gives the fluent `.layer(...)` syntax (see [16 — extension traits](16-extension-traits-and-blanket-impls.md)). When the stack must be picked at runtime, forward the trait for `Box<S>` and box each layer once.

```rust
use std::mem::size_of_val;

pub trait Service {
    fn call(&mut self, req: &str) -> Result<String, String>;
}

// Closures become services through a tiny newtype. A blanket `impl<F: FnMut..> Service for F`
// would be rejected (E0119) next to the Box impl below, because `Box<F>` is itself FnMut.
pub struct ServiceFn<F>(pub F);
impl<F: FnMut(&str) -> Result<String, String>> Service for ServiceFn<F> {
    fn call(&mut self, req: &str) -> Result<String, String> { (self.0)(req) }
}

// The fix for the E0277 above: Box<dyn Service> (any Box<S>) is a Service.
impl<S: Service + ?Sized> Service for Box<S> {
    fn call(&mut self, req: &str) -> Result<String, String> { (**self).call(req) }
}

/// A layer turns a service into a (usually bigger) service.
pub trait Layer<S> {
    type Service: Service;
    fn layer(&self, inner: S) -> Self::Service;
}

pub struct Logged<S> { inner: S, tag: &'static str }
impl<S: Service> Service for Logged<S> {
    fn call(&mut self, req: &str) -> Result<String, String> {
        println!("[{}] -> {req}", self.tag);
        let r = self.inner.call(req);
        println!("[{}] <- {r:?}", self.tag);
        r
    }
}

pub struct Retry<S> { inner: S, max: u32 }
impl<S: Service> Service for Retry<S> {
    fn call(&mut self, req: &str) -> Result<String, String> {
        let mut last = self.inner.call(req);
        for _ in 1..self.max {
            if last.is_ok() { break; }
            last = self.inner.call(req);
        }
        last
    }
}

pub struct LogLayer(pub &'static str);
pub struct RetryLayer(pub u32);
impl<S: Service> Layer<S> for LogLayer {
    type Service = Logged<S>;
    fn layer(&self, inner: S) -> Logged<S> { Logged { inner, tag: self.0 } }
}
impl<S: Service> Layer<S> for RetryLayer {
    type Service = Retry<S>;
    fn layer(&self, inner: S) -> Retry<S> { Retry { inner, max: self.0 } }
}

/// Fluent syntax: `service.layer(L)`; order of calls = order of wrapping.
pub trait ServiceExt: Service + Sized {
    fn layer<L: Layer<Self>>(self, l: L) -> L::Service { l.layer(self) }
}
impl<S: Service> ServiceExt for S {}

// Runtime-chosen stack: pay for a Box per layer, only here.
fn build(flags: &[&str], base: Box<dyn Service>) -> Box<dyn Service> {
    flags.iter().fold(base, |acc, f| match *f {
        "log" => Box::new(Logged { inner: acc, tag: "dyn" }),
        "retry" => Box::new(Retry { inner: acc, max: 3 }),
        _ => acc,
    })
}

fn main() {
    let mut n = 0;
    let flaky = move |req: &str| {
        n += 1;
        if n < 3 { Err(format!("boom {n}")) } else { Ok(req.to_uppercase()) }
    };
    // Static stack: Logged<Retry<closure>>, one value, no heap.
    let mut svc = ServiceFn(flaky).layer(RetryLayer(5)).layer(LogLayer("app"));
    println!("{:?}", svc.call("hi"));
    println!("static stack = {} bytes", size_of_val(&svc));

    let mut dynsvc = build(&["retry", "log"], Box::new(ServiceFn(|r: &str| Ok(r.repeat(2)))));
    println!("{:?}", dynsvc.call("ab"));
}
```

Output: the log shows a single `-> hi` / `<- Ok("HI")` pair, because `Retry` sits inside `Logged` and absorbed the two failures; then `static stack = 24 bytes` (the closure's counter, the retry limit, and the 16-byte `&'static str` tag, packed together), then the dynamic stack's own log lines and `Ok("abab")`. Swap the two `.layer(...)` calls and the log would print each failed attempt: the order is visible in the types, `Logged<Retry<_>>` versus `Retry<Logged<_>>`.

### Middleware as plain closures

When the "service" is one function, you do not need traits. A middleware is a function from handler to handler, and composition is function composition:

```rust
fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

fn logging(next: impl Fn(&str) -> String) -> impl Fn(&str) -> String {
    move |req| {
        println!("req  {req}");
        let out = next(req);
        println!("resp {out}");
        out
    }
}
fn shout(next: impl Fn(&str) -> String) -> impl Fn(&str) -> String {
    move |req| next(req).to_uppercase()
}

fn main() {
    // Outermost middleware is written last-applied: logging sees the shouted response.
    let app = logging(shout(|r: &str| format!("hello {r}")));
    println!("{}", app("world"));
    let f = compose(|x: i32| x + 1, |y| y * 2);
    println!("{}", f(3)); // 8
}
```

Each closure has its own unnameable type and captures `next` by value (`move`), so the whole stack is again one value, inlined. Use `Box<dyn Fn(&str) -> String>` where the list of middleware is data (a `Vec` built at startup).

### Adapter: newtype, `From`, and bridging two traits

An adapter makes a type fit an interface it does not have. Because of the orphan rule the shape is always: **own a new type, implement the foreign trait for it**. `From` conversions make construction and `?` painless.

```rust
use std::fmt::{self, Write as _};
use std::io;

/// Newtype adapter: borrowed bytes that Display as hex. The orphan rule is satisfied
/// because `Hex` is our type.
pub struct Hex<'a>(pub &'a [u8]);
impl fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}
impl<'a> From<&'a [u8]> for Hex<'a> { fn from(b: &'a [u8]) -> Self { Hex(b) } }

/// Trait-to-trait adapter: lets `write!` (fmt::Write) target any io::Write.
/// fmt::Error carries no payload, so the real io::Error is stashed.
pub struct FmtToIo<W: io::Write> { pub inner: W, pub error: Option<io::Error> }
impl<W: io::Write> fmt::Write for FmtToIo<W> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.inner.write_all(s.as_bytes()).map_err(|e| { self.error = Some(e); fmt::Error })
    }
}

/// Error adapter: each foreign error converts via From, so `?` just works.
#[derive(Debug)]
pub enum AppError { Io(io::Error), Parse(std::num::ParseIntError) }
impl From<io::Error> for AppError { fn from(e: io::Error) -> Self { AppError::Io(e) } }
impl From<std::num::ParseIntError> for AppError { fn from(e: std::num::ParseIntError) -> Self { AppError::Parse(e) } }

fn parse_and_write(out: &mut impl io::Write, s: &str) -> Result<(), AppError> {
    let n: i32 = s.parse()?;       // ParseIntError -> AppError
    writeln!(out, "{n}")?;         // io::Error -> AppError
    Ok(())
}

fn main() {
    let mut a = FmtToIo { inner: Vec::new(), error: None };
    write!(a, "{}", Hex(&[0xde, 0xad, 0xbe, 0xef])).unwrap();
    println!("{}", String::from_utf8(a.inner).unwrap()); // deadbeef

    let mut out = Vec::new();
    println!("{:?}", parse_and_write(&mut out, "42"));  // Ok(())
    println!("{:?}", parse_and_write(&mut out, "x"));   // Err(Parse(ParseIntError { kind: InvalidDigit }))
}
```

## Why this works in Rust

- **A generic wrapper is a type, not a pointer.** `Logged<Retry<F>>` has the layout of its fields side by side; `size_of_val` above printed 24 bytes for the entire stack. There is no vtable and each `call` is a direct call the optimizer can inline through all layers.
- **Traits are implemented per type, including blanket impls.** `impl<S: Service + ?Sized> Service for Box<S>` is a one-line bridge that makes boxes first-class citizens. (Coherence bites here: a second blanket impl over all `FnMut` closures would overlap with the `Box<S>` one, since `Box<F>` is `FnMut` too, hence the `ServiceFn` newtype.) `?Sized` is what lets `S` be `dyn Service`.
- **`dyn` stays available but opt-in.** Because the layers are generic, `Box<Logged<Box<dyn Service>>>` also works, so you pick static or dynamic *per use site*, not per library design.
- **The orphan rule is coherence in disguise.** If any crate could implement any trait for any type, adding a dependency could break your build or silently change behaviour. A newtype is a zero-cost way to own the pair: `size_of::<Hex>()` equals the size of the slice reference it wraps.
- **`From` plus `?`** gives implicit, *explicit-in-the-signature* conversion at error boundaries. The conversion is one trait impl, found by type inference.

## Variants and trade-offs

| Technique | Cost | Stack shape known when | Reach for it when |
|---|---|---|---|
| Generic wrapper struct (`Logged<S>`) | Zero (inlined), compile time grows with stack variety | Compile time | Stack is fixed per build; library code (tower-style layers) |
| `Box<dyn Service>` per layer | One allocation plus indirect call per layer | Runtime | Stack depends on config or plugins |
| Closure-to-closure middleware | Zero; unnameable types | Compile time | One function-shaped service; quick scripts, small servers |
| `Vec<Box<dyn Fn(...)>>` interceptor list | Indirect call per entry | Runtime | Ordered, user-registered hooks (see project 14) |
| Newtype + trait impl (adapter) | Zero | Compile time | Foreign type needs a foreign trait; invariants on an existing type |
| `Deref` on the newtype | Zero | Compile time | Read-only convenience only; **not** a way to simulate inheritance |

**When NOT to use a decorator:** if the "layer" must see or change *the inside* of the wrapped service (not just the call), you have two components with a bigger interface; model that explicitly. If there is only one concern ever, call a function. Do not give every service its own bespoke generic wrapper when an `Iterator`-style adapter or a closure does the job.

**Costs worth knowing:** deeply nested generic types produce long compiler error messages and code-size growth (each stack shape is monomorphized separately); box a layer at a boundary to cut the type. `Deref` on a newtype hides which methods come from where; prefer explicit delegating methods or `AsRef`/`Borrow`.

## Seen in the standard library

- **`BufReader<R>`, `BufWriter<W>`, `Read::take`, `Read::chain`** are decorators with exactly the `Logged<S>` shape.
- **`Iterator` adapters** (`Map`, `Rev`, `Peekable`, `Take`) are generic wrappers implementing the same trait, so `iter.map(..).rev()` is a statically known nest, like the layer stack.
- **`impl<W: Write + ?Sized> Write for Box<W>` and `for &mut W`** are the forwarding impls that make a `Box<dyn Write>` usable where `W: Write` is required.
- **`Reverse<T>` and `Wrapping<T>`** are newtype adapters that change the `Ord` and arithmetic behaviour of an existing type without touching it.

```rust
use std::cmp::Reverse;
use std::io::{BufRead, BufReader, Read, Write};
use std::num::Wrapping;

fn main() {
    let data = b"line1\nline2\nline3\n";
    let lines: Vec<String> = BufReader::new(&data[..]).take(12).lines().map(|l| l.unwrap()).collect();
    println!("{lines:?}"); // ["line1", "line2"]

    let mut w: Box<dyn Write> = Box::new(Vec::new()); // works because Box<W: ?Sized> forwards
    writeln!(w, "hi").unwrap();

    let mut v = vec![3, 1, 2];
    v.sort_by_key(|&x| Reverse(x));
    println!("{v:?} {}", (Wrapping(250u8) + Wrapping(10)).0); // [3, 2, 1] 4
}
```

## Apply it

1. **Project 14 (plugin-bus), [../projects/14-plugin-bus.md](../projects/14-plugin-bus.md).** Rebuild the middleware chain twice: once with `Vec<Box<dyn Middleware>>`, once with generic `Layer`s as above, and compare `size_of_val` and a micro-benchmark. Self-check: which version lets a plugin choose its position in the chain at load time, and what did the other buy you?
2. **Project 19 (chatd), [../projects/19-chatd.md](../projects/19-chatd.md).** Wrap the connection type in a `LineFramed<S: Read + Write>` decorator and a `RateLimited<S>`; both should implement `Read`/`Write` themselves so room code never learns they exist. Self-check: can a unit test pass a `Cursor<Vec<u8>>` through the same stack with no sockets?
3. **Project 29 (lsmlite), [../projects/29-lsmlite.md](../projects/29-lsmlite.md).** Define a `Store` trait (get/put/delete) and write `WalStore<S>` (logs before delegating) and `CachedStore<S>` (hash map in front). Self-check: does `CachedStore<WalStore<Memtable>>` differ in crash behaviour from `WalStore<CachedStore<Memtable>>`? Write the test that proves it.
4. **Adapter drill, any project.** Find a place you convert foreign errors with `map_err` repeatedly and replace it with `From` impls and `?`. Self-check: which impls would the orphan rule have forbidden if you had tried to put `From` on the *foreign* side?

## Checklist

- Does each wrapper implement the same trait as what it wraps, so wrapping composes?
- Is the layer generic over the inner type, with `Box<dyn ..>` only where the shape is chosen at runtime?
- Did I add the forwarding impl for `Box<S>` / `&mut S` so boxed and borrowed values are accepted wherever `S` is?
- Is the order of layers meaningful and tested (log-outside-retry versus inside)?
- Does a foreign type need a trait? Then is the answer a newtype I own, not an attempt to bend the orphan rule?
- Are error conversions `From` impls used with `?` instead of ad-hoc `map_err` at every call site?
- Am I using `Deref` for convenience only, never to inherit behaviour?
